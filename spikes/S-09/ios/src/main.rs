//! The services of design 04 §4 on iOS and iPadOS. Asked once at the start, then the settings again at every notice.
#![allow(non_snake_case, reason = "UIKit's names")]
use objc2::{ClassType, DeclaredClass, declare_class, msg_send, msg_send_id, mutability, rc::Retained, runtime::{AnyClass, AnyObject, Sel}};
use objc2_foundation::{CGRect, MainThreadMarker, NSNotification, NSNotificationCenter, NSObjectProtocol, NSString};
use objc2_ui_kit::{UIApplication, UIApplicationDelegate, UIColor, UIResponder, UIScene, UISceneConnectionOptions, UISceneDelegate, UISceneSession, UIView, UIViewController, UIWindow, UIWindowScene};
use std::{cell::RefCell, ffi::{CString, c_char, c_int, c_void}};
unsafe extern "C" { fn dlopen(p: *const c_char, m: c_int) -> *mut c_void; fn dlsym(h: *mut c_void, n: *const c_char) -> *mut c_void; }
type Obj = Option<Retained<AnyObject>>;
fn say(service: &str, asked: &str, answer: &str) { println!("{{\"service\":{service:?},\"asked\":{asked:?},\"answer\":{answer:?}}}"); }
fn class(n: &str) -> Option<&'static AnyClass> { AnyClass::get(n) }
fn symbol(n: &str) -> *mut c_void { unsafe { dlsym(-2isize as *mut c_void, CString::new(n).unwrap().as_ptr()) } }
fn flag(n: &str) -> String { let p = symbol(n); if p.is_null() { return "missing".into(); } let f: extern "C" fn() -> bool = unsafe { std::mem::transmute(p) }; f().to_string() }
fn words(o: &Obj) -> String { o.as_ref().map_or("none".into(), |o| { let d: Retained<NSString> = unsafe { msg_send_id![&**o, description] }; d.to_string() }) }
fn has(service: &str, name: &str, methods: &[&str]) { let Some(c) = class(name) else { say(service, name, "no such class"); return }; let missing: Vec<_> = methods.iter().filter(|m| { let s = Sel::register(&m[1..]); if m.starts_with('+') { c.class_method(s).is_none() } else { c.instance_method(s).is_none() } }).collect(); say(service, &format!("{name} {}", methods.join(" ")), &if missing.is_empty() { "there".into() } else { format!("missing {missing:?}") }); }
/// What a person can change, as one line.
fn settings(view: &Host) -> String { unsafe {
    let t: Retained<AnyObject> = msg_send_id![view, traitCollection]; let style: isize = msg_send![&t, userInterfaceStyle]; let contrast: isize = msg_send![&t, accessibilityContrast]; let size: Obj = msg_send_id![&t, preferredContentSizeCategory]; let dir: isize = msg_send![&t, layoutDirection]; let w: isize = msg_send![&t, horizontalSizeClass];
    format!("{}, contrast {}, text {}, {}, {} width, less motion {}, less transparency {}, bold {}, VoiceOver {}, Switch Control {}", if style == 2 { "dark" } else { "light" }, if contrast == 1 { "high" } else { "normal" }, words(&size).replace("UICTContentSizeCategory", ""), if dir == 1 { "right to left" } else { "left to right" }, if w == 1 { "compact" } else { "regular" }, flag("UIAccessibilityIsReduceMotionEnabled"), flag("UIAccessibilityIsReduceTransparencyEnabled"), flag("UIAccessibilityIsBoldTextEnabled"), flag("UIAccessibilityIsVoiceOverRunning"), flag("UIAccessibilityIsSwitchControlRunning")) } }
const NOTICES: [&str; 12] = ["UIAccessibilityReduceMotionStatusDidChangeNotification", "UIAccessibilityReduceTransparencyStatusDidChangeNotification", "UIAccessibilityDarkerSystemColorsStatusDidChangeNotification", "UIAccessibilityBoldTextStatusDidChangeNotification", "UIAccessibilityVoiceOverStatusDidChangeNotification", "UIContentSizeCategoryDidChangeNotification", "NSCurrentLocaleDidChangeNotification", "NSProcessInfoPowerStateDidChangeNotification", "NSProcessInfoThermalStateDidChangeNotification", "UIApplicationDidReceiveMemoryWarningNotification", "UIApplicationSignificantTimeChangeNotification", "UIKeyboardWillChangeFrameNotification"];
declare_class!(
    pub struct Host;
    unsafe impl ClassType for Host { type Super = UIView; type Mutability = mutability::MainThreadOnly; const NAME: &'static str = "S09Host"; }
    impl DeclaredClass for Host {}
    unsafe impl Host {
        #[method(noted:)] fn noted(&self, n: &NSNotification) { let name = unsafe { n.name() }; say("told", &name.to_string(), &settings(self)); }
        #[method(traitCollectionDidChange:)] fn changed(&self, _: Option<&AnyObject>) { say("told", "traitCollectionDidChange", &settings(self)); }
        #[method(safeAreaInsetsDidChange)] fn insets(&self) { let i = self.safeAreaInsets(); say("insets", "safeAreaInsets", &format!("{} {} {} {}", i.top, i.left, i.bottom, i.right)); }
        #[method(open:)] fn open(&self, which: &NSString) { let which = which.to_string(); say("opened", &which, "asked"); unsafe { open(self, &which) }; }
        #[method(tick:)] fn tick(&self, link: &AnyObject) { let from: f64 = unsafe { msg_send![link, timestamp] }; let to: f64 = unsafe { msg_send![link, targetTimestamp] }; say("refresh rate", "CADisplayLink", &format!("{:.0} Hz now", 1.0 / (to - from))); let () = unsafe { msg_send![link, invalidate] }; }
    }
);
unsafe impl NSObjectProtocol for Host {}
/// Opens one of the system's own panels over the view.
unsafe fn open(view: &Host, which: &str) { unsafe {
    let window: Retained<AnyObject> = msg_send_id![view, window]; let root: Retained<AnyObject> = msg_send_id![&window, rootViewController]; let none: *const AnyObject = std::ptr::null(); let text = |t: &str| NSString::from_str(t); let list = |o: &AnyObject| -> Retained<AnyObject> { msg_send_id![class("NSArray").unwrap(), arrayWithObject: o] };
    let panel: Retained<AnyObject> = match which {
        "file" => { let t: Retained<AnyObject> = msg_send_id![class("UTType").unwrap(), typeWithIdentifier: &*text("public.item")]; let l = list(&t); msg_send_id![msg_send_id![class("UIDocumentPickerViewController").unwrap(), alloc], initForOpeningContentTypes: &*l, asCopy: true] }
        "photos" => { let c: Retained<AnyObject> = msg_send_id![class("PHPickerConfiguration").unwrap(), new]; msg_send_id![msg_send_id![class("PHPickerViewController").unwrap(), alloc], initWithConfiguration: &*c] }
        "share" => { let t = text("S-09"); let l = list((&*t).as_ref()); msg_send_id![msg_send_id![class("UIActivityViewController").unwrap(), alloc], initWithActivityItems: &*l, applicationActivities: none] }
        "print" => { let p: Retained<AnyObject> = msg_send_id![class("UIPrintInteractionController").unwrap(), sharedPrintController]; let f: Retained<AnyObject> = msg_send_id![msg_send_id![class("UISimpleTextPrintFormatter").unwrap(), alloc], initWithText: &*text("S-09")]; let () = msg_send![&p, setPrintFormatter: &*f]; let ok: bool = msg_send![&p, presentAnimated: true, completionHandler: none]; say("opened", "print", &format!("shown {ok}")); return; }
        "notify" => { let c: Retained<AnyObject> = msg_send_id![class("UNUserNotificationCenter").unwrap(), currentNotificationCenter]; let done = block2::RcBlock::new(|ok: objc2::runtime::Bool, _: *mut AnyObject| say("came back", "notify", &ok.as_bool().to_string())); let () = msg_send![&c, requestAuthorizationWithOptions: 7usize, completionHandler: &*done]; return; }
        _ => return say("opened", which, "unknown"),
    };
    let () = msg_send![&root, presentViewController: &*panel, animated: true, completion: none];
} }
fn ask(view: &Host) { unsafe {
    say("settings", "traitCollection, UIAccessibility", &settings(view));
    let s: Retained<AnyObject> = msg_send_id![class("UIScreen").unwrap(), mainScreen]; let hz: isize = msg_send![&s, maximumFramesPerSecond]; let k: f64 = msg_send![&s, nativeScale]; let head: f64 = msg_send![&s, potentialEDRHeadroom]; say("screen", "UIScreen", &format!("up to {hz} Hz, {k}x, headroom {head:.1}"));
    let link: Retained<AnyObject> = msg_send_id![class("CADisplayLink").unwrap(), displayLinkWithTarget: view, selector: objc2::sel!(tick:)]; let run: Retained<AnyObject> = msg_send_id![class("NSRunLoop").unwrap(), mainRunLoop]; let mode = NSString::from_str("kCFRunLoopDefaultMode"); let () = msg_send![&link, addToRunLoop: &*run, forMode: &*mode];
    let pi: Retained<AnyObject> = msg_send_id![class("NSProcessInfo").unwrap(), processInfo]; let low: bool = msg_send![&pi, isLowPowerModeEnabled]; let hot: isize = msg_send![&pi, thermalState]; say("power and heat", "NSProcessInfo", &format!("low power {low}, thermal {hot}"));
    let accent: Obj = msg_send_id![view, tintColor]; say("accent colour", "UIView.tintColor", if accent.is_some() { "a colour" } else { "none" });
    let ctx: Retained<AnyObject> = msg_send_id![class("LAContext").unwrap(), new]; let ok: bool = msg_send![&ctx, canEvaluatePolicy: 1isize, error: std::ptr::null_mut::<*mut AnyObject>()]; let kind: isize = msg_send![&ctx, biometryType]; say("biometric confirmation", "LAContext.canEvaluatePolicy", &format!("{ok}, kind {kind} (2 is Face ID)"));
    let h: Obj = msg_send_id![class("CHHapticEngine").unwrap(), capabilitiesForHardware]; let can: bool = h.as_ref().is_some_and(|h| msg_send![&**h, supportsHaptics]); say("haptics", "CHHapticEngine.capabilitiesForHardware", &format!("supports haptics {can}"));
    let mm: Retained<AnyObject> = msg_send_id![class("CMMotionManager").unwrap(), new]; let can: bool = msg_send![&mm, isDeviceMotionAvailable]; say("attitude", "CMMotionManager.isDeviceMotionAvailable", &can.to_string());
    let pip: bool = msg_send![class("AVPictureInPictureController").unwrap(), isPictureInPictureSupported]; say("picture in picture", "AVPictureInPictureController", &pip.to_string()); let pay: bool = msg_send![class("PKPaymentAuthorizationController").unwrap(), canMakePayments]; say("payment", "PKPaymentAuthorizationController", &pay.to_string());
}
    for n in NOTICES { say("notice", n, if symbol(n).is_null() { "missing" } else { "there" }); }
    has("open and save", "UIDocumentPickerViewController", &["-initForOpeningContentTypes:asCopy:", "-initForExportingURLs:asCopy:"]); has("choose photos", "PHPickerViewController", &["-initWithConfiguration:"]); has("share", "UIActivityViewController", &["-initWithActivityItems:applicationActivities:"]); has("print", "UIPrintInteractionController", &["+sharedPrintController", "+isPrintingAvailable"]); has("notifications and badge", "UNUserNotificationCenter", &["+currentNotificationCenter", "-addNotificationRequest:withCompletionHandler:", "-setBadgeCount:withCompletionHandler:"]); has("quick actions", "UIApplicationShortcutItem", &["-initWithType:localizedTitle:"]);
    has("hardware-keyboard menu", "UIMenuSystem", &["+mainSystem", "-setNeedsRebuild"]); has("context menu", "UIContextMenuInteraction", &["-initWithDelegate:"]); has("simple haptics", "UIImpactFeedbackGenerator", &["-prepare", "-impactOccurredWithIntensity:"]); has("system glass", "UIGlassEffect", &["+effectWithStyle:", "-setTintColor:", "-setInteractive:"]); has("passkeys", "ASAuthorizationPlatformPublicKeyCredentialProvider", &["-initWithRelyingPartyIdentifier:"]); has("clipboard", "UIPasteboard", &["+generalPasteboard", "-setItemProviders:"]); has("drag and drop", "UIDragInteraction", &["-initWithDelegate:"]); has("send to another device", "AVRoutePickerView", &["-setPrioritizesVideoDevices:"]); has("now playing", "MPNowPlayingInfoCenter", &["+defaultCenter", "-setNowPlayingInfo:"]); has("play video", "AVPlayerItemVideoOutput", &["-copyPixelBufferForItemTime:itemTimeForDisplay:"]); has("display sleep", "UIApplication", &["-setIdleTimerDisabled:"]); has("keyboard follows", "UIKeyboardLayoutGuide", &["-setUsesBottomSafeArea:"]); has("open a URL", "UIApplication", &["-openURL:options:completionHandler:"]); has("scroll physics", "UIScrollView", &["-setDecelerationRate:"]);
}
declare_class!(
    struct Delegate;
    unsafe impl ClassType for Delegate { type Super = UIResponder; type Mutability = mutability::MainThreadOnly; const NAME: &'static str = "S09Delegate"; }
    impl DeclaredClass for Delegate {}
    unsafe impl NSObjectProtocol for Delegate {}
    unsafe impl UIApplicationDelegate for Delegate { #[method(application:didFinishLaunchingWithOptions:)] fn launched(&self, _: &UIApplication, _: Option<&AnyObject>) -> bool { true } }
);
declare_class!(
    struct Scene;
    unsafe impl ClassType for Scene { type Super = UIResponder; type Mutability = mutability::MainThreadOnly; const NAME: &'static str = "S09Scene"; }
    impl DeclaredClass for Scene { type Ivars = RefCell<Option<Retained<UIWindow>>>; }
    unsafe impl NSObjectProtocol for Scene {}
    unsafe impl Scene { #[method_id(init)] fn init(this: objc2::rc::Allocated<Self>) -> Option<Retained<Self>> { let this = this.set_ivars(RefCell::new(None)); unsafe { msg_send_id![super(this), init] } } }
    unsafe impl UISceneDelegate for Scene {
        #[method(scene:willConnectToSession:options:)]
        fn connect(&self, scene: &UIScene, _: &UISceneSession, _: &UISceneConnectionOptions) {
            let m = MainThreadMarker::from(self); let scene: &UIWindowScene = unsafe { &*std::ptr::from_ref(scene).cast() }; let w = unsafe { UIWindow::initWithWindowScene(m.alloc(), scene) }; let c = unsafe { UIViewController::new(m) }; let view: Retained<Host> = unsafe { msg_send_id![m.alloc::<Host>(), initWithFrame: CGRect::ZERO] }; let white = unsafe { UIColor::whiteColor() }; view.setBackgroundColor(Some(&white));
            for n in NOTICES { let p = symbol(n) as *const *const NSString; if !p.is_null() { unsafe { NSNotificationCenter::defaultCenter().addObserver_selector_name_object(&view, objc2::sel!(noted:), Some(&**p), None) }; } }
            c.setView(Some(&view)); w.setRootViewController(Some(&c)); w.makeKeyAndVisible(); *self.ivars().borrow_mut() = Some(w);
            if let Some(which) = std::env::args().skip_while(|a| a != "--open").nth(1) { let w = NSString::from_str(&which); unsafe { let () = msg_send![&view, performSelector: objc2::sel!(open:), withObject: &*w, afterDelay: 1.5f64]; } } else { ask(&view); }
        }
        #[method(sceneDidEnterBackground:)] fn background(&self, _: &UIScene) { say("told", "sceneDidEnterBackground", ""); }
        #[method(sceneDidBecomeActive:)] fn active(&self, _: &UIScene) { say("told", "sceneDidBecomeActive", ""); }
    }
);
fn main() {
    for f in ["LocalAuthentication", "CoreHaptics", "CoreMotion", "AVKit", "AVFoundation", "PassKit", "PhotosUI", "UserNotifications", "AuthenticationServices", "MediaPlayer", "QuartzCore", "UniformTypeIdentifiers"] { let p = CString::new(format!("/System/Library/Frameworks/{f}.framework/{f}")).unwrap(); if unsafe { dlopen(p.as_ptr(), 1) }.is_null() { say("framework", f, "absent"); } }
    let _ = (Delegate::class(), Scene::class()); let name = NSString::from_str(Delegate::NAME); let args = Vec::<*mut c_char>::from([std::ptr::null_mut()]);
    #[link(name = "UIKit", kind = "framework")] unsafe extern "C" { fn UIApplicationMain(argc: i32, argv: *const *mut c_char, principal: *const NSString, delegate: *const NSString) -> i32; }
    unsafe { UIApplicationMain(0, args.as_ptr(), std::ptr::null(), &raw const *name) };
}

//! What an iPhone and an iPad play for a cue (design 07 §3): core's own
//! pattern where the motor takes one, and the system's where core names it.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadOnly};
use objc2_core_haptics::{
    CHHapticDeviceCapability, CHHapticDynamicParameterIDHapticIntensityControl, CHHapticEngine,
    CHHapticEvent, CHHapticEventParameter, CHHapticEventParameterIDHapticIntensity,
    CHHapticEventParameterIDHapticSharpness, CHHapticEventType, CHHapticEventTypeHapticContinuous,
    CHHapticEventTypeHapticTransient, CHHapticParameterCurve, CHHapticParameterCurveControlPoint,
    CHHapticPattern, CHHapticPatternPlayer, CHHapticTimeImmediate,
};
use objc2_foundation::{NSArray, NSError};
use objc2_ui_kit::{
    UIDevice, UIImpactFeedbackGenerator, UIImpactFeedbackStyle, UINotificationFeedbackGenerator,
    UINotificationFeedbackType, UISelectionFeedbackGenerator, UIUserInterfaceIdiom, UIView,
};
use prismata_core::haptics::{ApplePattern, Beat, Cue, Notice, Plays, Weight};

use crate::service::{Haptics, Refusal, Spacing};

type Made<T> = Result<T, Retained<NSError>>;

/// The touch feedback of the view Prismata draws in.
pub struct TouchHaptics {
    view: Retained<UIView>,
    spacing: Spacing,
    /// Made for the first cue. The system may take it away, and the next cue
    /// makes another.
    engine: RefCell<Option<Retained<CHHapticEngine>>>,
}

impl core::fmt::Debug for TouchHaptics {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("TouchHaptics").finish_non_exhaustive()
    }
}

impl TouchHaptics {
    /// For what is touched in `view`.
    #[must_use]
    pub fn new(view: Retained<UIView>) -> Self {
        Self {
            view,
            spacing: Spacing::default(),
            engine: RefCell::default(),
        }
    }

    /// Whether this device can be felt: an iPhone, or an iPad, whose Pencil or
    /// trackpad may. An iPad does not say whether it has one.
    #[must_use]
    pub fn available(&self) -> bool {
        plays_patterns() || self.is_ipad()
    }

    fn is_ipad(&self) -> bool {
        UIDevice::currentDevice(self.view.mtm()).userInterfaceIdiom() == UIUserInterfaceIdiom::Pad
    }

    fn system(&self, pattern: ApplePattern) -> Result<(), Refusal> {
        match pattern {
            ApplePattern::Selection => {
                UISelectionFeedbackGenerator::feedbackGeneratorForView(&self.view)
                    .selectionChanged();
            }
            ApplePattern::Notification(notice) => {
                UINotificationFeedbackGenerator::feedbackGeneratorForView(&self.view)
                    .notificationOccurred(match notice {
                        Notice::Success => UINotificationFeedbackType::Success,
                        Notice::Warning => UINotificationFeedbackType::Warning,
                        Notice::Error => UINotificationFeedbackType::Error,
                    });
            }
            ApplePattern::Impact(weight, strength) => {
                let generator = UIImpactFeedbackGenerator::feedbackGeneratorWithStyle_forView(
                    match weight {
                        Weight::Soft => UIImpactFeedbackStyle::Soft,
                        Weight::Light => UIImpactFeedbackStyle::Light,
                        Weight::Medium => UIImpactFeedbackStyle::Medium,
                        Weight::Heavy => UIImpactFeedbackStyle::Heavy,
                        Weight::Rigid => UIImpactFeedbackStyle::Rigid,
                    },
                    &self.view,
                );
                generator.impactOccurredWithIntensity(strength.unwrap_or(1.0));
            }
            // The canvas generator's two need the point that was touched, which
            // comes with the Pencil's own input (F-11).
            ApplePattern::Alignment | ApplePattern::PathCompleted => {
                return Err(Refusal::Unsupported);
            }
        }
        Ok(())
    }

    /// Plays core's own pattern.
    #[allow(unsafe_code, reason = "Core Haptics, called as it asks")]
    fn own(&self, cue: Cue) -> Made<()> {
        let mut kept = self.engine.borrow_mut();
        let engine = match kept.take() {
            Some(engine) => engine,
            None => {
                // SAFETY: a plain initialiser, and two switches: it plays no
                // sound, and rests when nothing plays.
                unsafe {
                    let made = CHHapticEngine::initAndReturnError(CHHapticEngine::alloc())?;
                    made.setPlaysHapticsOnly(true);
                    made.setAutoShutdownEnabled(true);
                    made
                }
            }
        };
        // SAFETY: the engine is this one's own. On a failure it is dropped,
        // and the next cue makes another.
        unsafe {
            engine.startAndReturnError()?;
            for pattern in patterns(&cue.pattern())? {
                engine
                    .createPlayerWithPattern_error(&pattern)?
                    .startAtTime_error(CHHapticTimeImmediate)?;
            }
        }
        *kept = Some(engine);
        Ok(())
    }
}

impl Haptics for TouchHaptics {
    fn play(&self, cue: Cue) -> Result<(), Refusal> {
        let phone = plays_patterns();
        let plays = if phone {
            cue.iphone()
        } else if self.is_ipad() {
            cue.pencil()
        } else {
            Plays::Nothing
        };
        if plays == Plays::Nothing || (plays == Plays::Own && !phone) {
            return Err(Refusal::Unsupported);
        }
        if !self.spacing.allows(cue, Instant::now()) {
            return Ok(());
        }
        match plays {
            Plays::System(pattern) => self.system(pattern),
            _ => self.own(cue).map_err(|_| Refusal::Failed),
        }
    }
}

/// Whether the motor takes a pattern of strengths: iPhones' do.
fn plays_patterns() -> bool {
    // SAFETY: a question about the device, with no input.
    #[allow(unsafe_code, reason = "asking about the device")]
    unsafe {
        CHHapticEngine::capabilitiesForHardware().supportsHaptics()
    }
}

/// Core's beats as the system's patterns, to be started together. Each hum
/// has one of its own, because a curve bends everything in its pattern.
///
/// # Errors
///
/// The system's own, for a pattern it will not take.
#[doc(hidden)]
#[allow(unsafe_code, reason = "Core Haptics, called as it asks")]
pub fn patterns(beats: &[Beat]) -> Made<Vec<Retained<CHHapticPattern>>> {
    let mut taps = Vec::new();
    let mut out = Vec::new();
    for beat in beats {
        // SAFETY: each constant is a string the framework exports for the life
        // of the process.
        unsafe {
            match *beat {
                Beat::Tap {
                    at,
                    strength,
                    crispness,
                } => taps.push(event(
                    CHHapticEventTypeHapticTransient,
                    at,
                    0.0,
                    strength,
                    crispness,
                )),
                Beat::Hum {
                    at,
                    until,
                    from,
                    to,
                    crispness,
                } => {
                    let most = from.max(to);
                    if most <= 0.0 || until <= at {
                        continue;
                    }
                    let hum = event(
                        CHHapticEventTypeHapticContinuous,
                        at,
                        until - at,
                        most,
                        crispness,
                    );
                    let points = [(at, from), (until, to)].map(|(when, strength)| {
                        CHHapticParameterCurveControlPoint::initWithRelativeTime_value(
                            CHHapticParameterCurveControlPoint::alloc(),
                            seconds(when),
                            single(strength / most),
                        )
                    });
                    let curve =
                        CHHapticParameterCurve::initWithParameterID_controlPoints_relativeTime(
                            CHHapticParameterCurve::alloc(),
                            CHHapticDynamicParameterIDHapticIntensityControl,
                            &NSArray::from_retained_slice(&points),
                            0.0,
                        );
                    out.push(CHHapticPattern::initWithEvents_parameterCurves_error(
                        CHHapticPattern::alloc(),
                        &NSArray::from_retained_slice(&[hum]),
                        &NSArray::from_retained_slice(&[curve]),
                    )?);
                }
            }
        }
    }
    if !taps.is_empty() {
        // SAFETY: a list of events, and no parameters over them.
        out.push(unsafe {
            CHHapticPattern::initWithEvents_parameters_error(
                CHHapticPattern::alloc(),
                &NSArray::from_retained_slice(&taps),
                &NSArray::new(),
            )?
        });
    }
    Ok(out)
}

#[allow(unsafe_code, reason = "Core Haptics, called as it asks")]
fn event(
    kind: &CHHapticEventType,
    at: f64,
    long: f64,
    strength: f64,
    crispness: f64,
) -> Retained<CHHapticEvent> {
    // SAFETY: the constants are strings the framework exports for the life of
    // the process; the numbers are core's.
    unsafe {
        let parameters = [
            (CHHapticEventParameterIDHapticIntensity, strength),
            (CHHapticEventParameterIDHapticSharpness, crispness),
        ]
        .map(|(id, value)| {
            CHHapticEventParameter::initWithParameterID_value(
                CHHapticEventParameter::alloc(),
                id,
                single(value),
            )
        });
        CHHapticEvent::initWithEventType_parameters_relativeTime_duration(
            CHHapticEvent::alloc(),
            kind,
            &NSArray::from_retained_slice(&parameters),
            seconds(at),
            seconds(long),
        )
    }
}

fn seconds(ms: f64) -> f64 {
    Duration::from_millis(1).mul_f64(ms).as_secs_f64()
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "the system takes a strength from 0 to 1 in single precision"
)]
fn single(value: f64) -> f32 {
    value as f32
}

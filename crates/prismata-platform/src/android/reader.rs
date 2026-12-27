//! What `TalkBack` and Switch Access read on Android (design 08 §3).
//!
//! `AccessKit`'s adapter says what each thing is. It marks no heading, tells no
//! place in a list, and passes on neither a thing's detail nor what can be done
//! with it by name. Its lower layer hands each node over before Android has it,
//! so the rest is added here.

use std::cell::{Cell, RefCell};

use accesskit_android::{Adapter, PlatformAction, QueuedEvents};
use jni::objects::{JClass, JIntArray, JObject, JObjectArray, JString};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::{Env, EnvUnowned, errors::ThrowRuntimeExAndDefault, jni_sig, jni_str};
use prismata_a11y::accesskit::{
    Action, ActionData, ActionHandler, ActionRequest, ActivationHandler, Node, NodeId, Role,
    Toggled, TreeId, TreeUpdate,
};
use prismata_a11y::announce::joined;
use prismata_a11y::{Announcement, Source};
use prismata_text::Change;

use super::view::{Bridge, native};
use super::{Asked, Object};

/// The view itself, as Android names it among its nodes.
const HOST: jint = -1;
// `AccessibilityNodeInfo`'s actions, and three that are `android.R.id`'s.
const FOCUS: jint = 1;
const CLICK: jint = 1 << 4;
const LONG_CLICK: jint = 1 << 5;
const READS: jint = 1 << 6;
const READS_NOT: jint = 1 << 7;
const COPY: jint = 1 << 14;
const PASTE: jint = 1 << 15;
const CUT: jint = 1 << 16;
const EXPAND: jint = 1 << 18;
const COLLAPSE: jint = 1 << 19;
const SET_TEXT: jint = 1 << 21;
const SHOW_ON_SCREEN: jint = 0x0102_0036;
/// `AccessibilityNodeInfo.FOCUS_ACCESSIBILITY`.
const FOCUS_READ: jint = 2;
/// The first of those that are done by name. Android wants a number that could
/// be a resource's, and no application has any so low.
const FIRST: jint = 0x0E00_0000;

// The order of the bits in `PrismataView.java`.
const HEADING: jint = 1;
const PRESSED_LONG: jint = 2;
const OPENS: jint = 4;
const CLOSES: jint = 8;
const WRONG: jint = 16;
const REQUIRED: jint = 32;
const EDITS: jint = 64;
const COPIES: jint = 128;
const SELECTED: jint = 256;
const PARTLY: jint = 512;
const CHOSEN: jint = 1024;

/// What assistive technology has been told.
#[derive(Default)]
pub(super) struct Reading {
    adapter: RefCell<Adapter>,
    active: Cell<bool>,
    /// What the library has the focus on, as it was told.
    focus: Cell<Option<NodeId>>,
    /// What `TalkBack` is on.
    read: Cell<Option<NodeId>>,
}

/// Gives the tree to the adapter, and what it asks to the library.
struct Handler<'a> {
    source: &'a dyn Source,
    active: &'a Cell<bool>,
    focus: &'a Cell<Option<NodeId>>,
}

impl ActivationHandler for Handler<'_> {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.active.set(true);
        let whole = self.source.whole();
        self.focus.set(whole.as_ref().map(|update| update.focus));
        whole
    }
}

impl ActionHandler for Handler<'_> {
    fn do_action(&mut self, request: ActionRequest) {
        self.source.act(&request);
    }
}

/// Only takes note of which node something was asked of.
struct Note(Option<NodeId>);

impl ActionHandler for Note {
    fn do_action(&mut self, request: ActionRequest) {
        self.0 = Some(request.target_node);
    }
}

impl Reading {
    /// Tells what the last frame changed.
    pub(super) fn frame(&self, env: &mut Env<'_>, view: &Object, source: &dyn Source) -> Asked<()> {
        if !self.active.get() {
            return Ok(());
        }
        let told = source.changes();
        if let Some(update) = told.update {
            self.focus.set(Some(update.focus));
            let events = self.adapter.borrow_mut().update_if_active(|| update);
            raise(env, view, events)?;
        }
        for Announcement { words, .. } in told.say {
            let words = env.new_string(words)?;
            env.call_method(
                view,
                jni_str!("say"),
                jni_sig!("(Ljava/lang/String;)V"),
                &[(&words).into()],
            )?;
        }
        Ok(())
    }

    /// The library's name for a node that Android knows by a number. The adapter
    /// keeps that to itself, but says it to whoever does what is asked: so the
    /// focus is asked for, and nothing is done.
    fn name(&self, env: &mut Env<'_>, id: jint) -> Asked<Option<NodeId>> {
        let Some(focus) = PlatformAction::from_java(env, FOCUS, &JObject::null())? else {
            return Ok(None);
        };
        let mut note = Note(None);
        let _ = self
            .adapter
            .borrow_mut()
            .perform_action(&mut note, id, &focus);
        Ok(note.0)
    }

    fn handler<'a>(&'a self, source: &'a dyn Source) -> Handler<'a> {
        Handler {
            source,
            active: &self.active,
            focus: &self.focus,
        }
    }
}

/// Android may ask again at once, and so nothing is held.
fn raise(env: &mut Env<'_>, view: &JObject<'_>, events: Option<QueuedEvents>) -> Asked<()> {
    events.map_or(Ok(()), |events| events.raise(env, view))
}

/// What is said of a node besides what the adapter says.
#[derive(Debug, Default)]
struct Extra {
    is: jint,
    /// Rows, columns and how many may be chosen, of a list; then the row and
    /// column of something in one.
    set: [jint; 5],
    kind: Option<&'static str>,
    hint: Option<String>,
    state: Option<String>,
    pane: Option<String>,
    acts: Vec<String>,
}

fn extra(node: &Node) -> Extra {
    let number = |at: usize| jint::try_from(at).unwrap_or(jint::MAX);
    let role = node.role();
    let across = role == Role::TabList;
    let count = node.size_of_set().map_or(0, number);
    let chosen = if node.is_multiselectable() {
        2
    } else {
        jint::from(matches!(
            role,
            Role::ListBox | Role::RadioGroup | Role::TabList
        ))
    };
    let at = node.position_in_set().map(number);
    let (row, column) = match at {
        Some(at) if role == Role::Tab => (0, at),
        Some(at) => (at, 0),
        None => (-1, -1),
    };
    let typed = matches!(
        role,
        Role::TextInput
            | Role::MultilineTextInput
            | Role::SearchInput
            | Role::EmailInput
            | Role::NumberInput
            | Role::PasswordInput
            | Role::PhoneNumberInput
            | Role::UrlInput
            | Role::DateInput
            | Role::TimeInput
    );
    let bits = [
        (role == Role::Heading, HEADING),
        (node.supports_action(Action::ShowContextMenu), PRESSED_LONG),
        (node.supports_action(Action::Expand), OPENS),
        (node.supports_action(Action::Collapse), CLOSES),
        (node.invalid().is_some(), WRONG),
        (node.is_required(), REQUIRED),
        (typed && !node.is_read_only() && !node.is_disabled(), EDITS),
        (typed, COPIES),
        (node.is_selected() == Some(true), SELECTED),
        (node.toggled() == Some(Toggled::Mixed), PARTLY),
        (
            node.text_selection().is_some_and(|s| s.anchor != s.focus),
            CHOSEN,
        ),
    ];
    let is = bits.iter().filter(|(yes, _)| *yes);
    let words = |words: Option<&str>| words.map(str::to_owned);
    let hint = joined(
        [node.description(), node.placeholder().filter(|_| typed)]
            .into_iter()
            .flatten()
            .map(str::to_owned),
    );
    Extra {
        is: is.fold(0, |all, (_, bit)| all | bit),
        set: [
            if across { count.min(1) } else { count },
            if across { count } else { 1 },
            chosen,
            row,
            column,
        ],
        kind: (role == Role::Switch).then_some("android.widget.Switch"),
        hint: (!hint.is_empty()).then_some(hint),
        // Of two, TalkBack reads what a thing is called and not what it is set
        // to.
        state: words(node.value().filter(|_| !typed && node.label().is_some())),
        pane: words(node.label().filter(|_| node.is_modal())),
        acts: node
            .custom_actions()
            .iter()
            .map(|act| act.description.clone())
            .collect(),
    }
}

/// Words for Java, or its nothing.
fn text<'l>(env: &mut Env<'l>, words: Option<&str>) -> Asked<JString<'l>> {
    match words {
        Some(words) => env.new_string(words),
        None => Ok(JString::null()),
    }
}

/// Adds to a node of Android's what the adapter left out.
fn add(env: &mut Env<'_>, view: &JObject<'_>, to: &JObject<'_>, node: &Node) -> Asked<()> {
    let extra = extra(node);
    let set = JIntArray::new(env, extra.set.len())?;
    set.set_region(env, 0, &extra.set)?;
    let kind = text(env, extra.kind)?;
    let hint = text(env, extra.hint.as_deref())?;
    let state = text(env, extra.state.as_deref())?;
    let pane = text(env, extra.pane.as_deref())?;
    let empty = env.new_string("")?;
    let acts = JObjectArray::<JString<'_>>::new(env, extra.acts.len(), &empty)?;
    for (at, act) in extra.acts.iter().enumerate() {
        let act = env.new_string(act)?;
        acts.set_element(env, at, &act)?;
    }
    env.call_method(
        view,
        jni_str!("add"),
        jni_sig!(
            "(Landroid/view/accessibility/AccessibilityNodeInfo;I[ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;I[Ljava/lang/String;)V"
        ),
        &[
            to.into(),
            extra.is.into(),
            (&set).into(),
            (&kind).into(),
            (&hint).into(),
            (&state).into(),
            (&pane).into(),
            FIRST.into(),
            (&acts).into(),
        ],
    )?;
    Ok(())
}

native!(Java_prismata_platform_PrismataView_node(env, bridge, view: JObject<'l>, id: jint) -> JObject<'l> {
    let reading = &bridge.reading;
    let node = reading.adapter.borrow_mut().create_accessibility_node_info(
        &mut reading.handler(&*bridge.source),
        env,
        &view,
        id,
    )?;
    let name = reading.name(env, id)?;
    finished(env, &bridge, &view, name, node)
});

native!(Java_prismata_platform_PrismataView_focused(env, bridge, view: JObject<'l>, kind: jint) -> JObject<'l> {
    let reading = &bridge.reading;
    let node = reading.adapter.borrow_mut().find_focus(
        &mut reading.handler(&*bridge.source),
        env,
        &view,
        kind,
    )?;
    let name = if kind == FOCUS_READ {
        reading.read.get()
    } else {
        reading.focus.get()
    };
    finished(env, &bridge, &view, name, node)
});

fn finished<'l>(
    env: &mut Env<'l>,
    bridge: &Bridge,
    view: &JObject<'_>,
    name: Option<NodeId>,
    node: JObject<'l>,
) -> Asked<JObject<'l>> {
    if !node.is_null()
        && let Some(name) = name
        && let Some(told) = bridge.source.node(name)
    {
        add(env, view, &node, &told)?;
    }
    Ok(node)
}

native!(Java_prismata_platform_PrismataView_hover(env, bridge, view: JObject<'l>, action: jint, x: jfloat, y: jfloat) -> jboolean {
    let reading = &bridge.reading;
    let events = reading.adapter.borrow_mut().on_hover_event(
        &mut reading.handler(&*bridge.source),
        action,
        x,
        y,
    );
    let did = events.is_some();
    raise(env, &view, events)?;
    Ok(did)
});

native!(Java_prismata_platform_PrismataView_perform(env, bridge, view: JObject<'l>, id: jint, action: jint, with: JObject<'l>) -> jboolean {
    let did = perform(env, &bridge, &view, (id, action), &with)?;
    if did {
        bridge.keys.changed();
    }
    Ok(did)
});

fn perform(
    env: &mut Env<'_>,
    bridge: &Bridge,
    view: &JObject<'_>,
    (id, action): (jint, jint),
    with: &JObject<'_>,
) -> Asked<bool> {
    let name = bridge.reading.name(env, id)?;
    let node = name.and_then(|name| Some((name, bridge.source.node(name)?)));
    let asks = |target_node, action, data| {
        bridge.source.act(&ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node,
            data,
        });
    };
    if let Some((name, node)) = node {
        let asked = match action {
            LONG_CLICK => Some((Action::ShowContextMenu, None)),
            EXPAND => Some((Action::Expand, None)),
            COLLAPSE => Some((Action::Collapse, None)),
            SHOW_ON_SCREEN => Some((Action::ScrollIntoView, None)),
            _ => {
                let which = action.checked_sub(FIRST).filter(|which| *which >= 0);
                let act = which.and_then(|w| node.custom_actions().iter().find(|a| a.id == w));
                act.map(|a| (Action::CustomAction, Some(ActionData::CustomAction(a.id))))
            }
        };
        if let Some((asked, data)) = asked {
            // The window's own node is brought nowhere, and so is not asked.
            let can = id != HOST && node.supports_action(asked);
            if can {
                asks(name, asked, data);
            }
            return Ok(can);
        }
        let edits = match action {
            COPY => Some(Change::Copy),
            CUT => Some(Change::Cut),
            PASTE => Some(Change::Paste),
            _ => None,
        };
        if let Some(edits) = edits {
            return Ok(bridge.types_into(name.0) && bridge.does(edits));
        }
        if action == SET_TEXT {
            let words = env
                .call_method(
                    view,
                    jni_str!("wanted"),
                    jni_sig!("(Landroid/os/Bundle;)Ljava/lang/String;"),
                    &[with.into()],
                )?
                .l()?;
            let words = env.cast_local::<JString<'_>>(words)?.try_to_string(env)?;
            asks(
                name,
                Action::SetValue,
                Some(ActionData::Value(words.into_boxed_str())),
            );
            return Ok(true);
        }
        // The focus alone would not bring the keyboard back once it was put away.
        if action == CLICK && bridge.types_into(name.0) {
            env.call_method(view, jni_str!("show"), jni_sig!("()V"), &[])?;
        }
    }
    let Some(asked) = PlatformAction::from_java(env, action, with)? else {
        return Ok(false);
    };
    let reading = &bridge.reading;
    let events = reading.adapter.borrow_mut().perform_action(
        &mut reading.handler(&*bridge.source),
        id,
        &asked,
    );
    let did = events.is_some();
    match action {
        READS if did => reading.read.set(name),
        READS_NOT if did && reading.read.get() == name => reading.read.set(None),
        _ => {}
    }
    raise(env, view, events)?;
    Ok(did)
}

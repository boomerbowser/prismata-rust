//! A form that is filled in and sent (`PrismataForm`), in the shape Prismata
//! React gives it: what is wrong with each field, and how far sending it is.
//!
//! The values are the application's own, in its state, and so is this. It keeps
//! what the two have in common: a rule here and an answer from a server put the
//! same mark on the same field, and what is sent once is not sent twice.
//!
//! ```
//! # use prismata_ui::prismata_form::{Issues, PrismataForm};
//! let mut form = PrismataForm::<String>::new(["email", "name"]);
//! let check = |email: &String| match email.contains('@') {
//!     true => Ok(email.clone()),
//!     false => Err(Issues::on("email", "That is not an address")),
//! };
//! assert!(form.submit(&"ann".to_owned(), &check).is_none());
//! assert_eq!(form.issues_of("email"), ["That is not an address"]);
//! let sent = form.submit(&"ann@example.com".to_owned(), &check).expect("it is one");
//! // … send `sent.value`, in whatever way the application does, and then:
//! form.settle(sent.ticket, Ok(()), |_| None);
//! assert!(form.succeeded());
//! ```

use std::collections::BTreeMap;
use std::future::Future;

/// What is wrong: with each field, and with none of them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Issues {
    fields: BTreeMap<String, Vec<String>>,
    form: Vec<String>,
}

impl Issues {
    /// Nothing.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// One thing, with a field.
    #[must_use]
    pub fn on(field: impl Into<String>, says: impl Into<String>) -> Self {
        Self::none().and_on(field, says)
    }

    /// One thing, with no field of its own.
    #[must_use]
    pub fn overall(says: impl Into<String>) -> Self {
        Self::none().and_overall(says)
    }

    /// And another thing with a field.
    #[must_use]
    pub fn and_on(mut self, field: impl Into<String>, says: impl Into<String>) -> Self {
        self.fields
            .entry(field.into())
            .or_default()
            .push(says.into());
        self
    }

    /// And another with none.
    #[must_use]
    pub fn and_overall(mut self, says: impl Into<String>) -> Self {
        self.form.push(says.into());
        self
    }

    /// Whether there is nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.form.is_empty()
    }
}

/// Checks what was filled in, and gives what is to be sent. A closure is one,
/// and so can any validation library be.
pub trait Validate<V> {
    /// What it makes of the values.
    type Output;

    /// What is to be sent, or what is wrong.
    ///
    /// # Errors
    ///
    /// What is wrong with the values.
    fn validate(&self, values: &V) -> Result<Self::Output, Issues>;
}

impl<V, O, F: Fn(&V) -> Result<O, Issues>> Validate<V> for F {
    type Output = O;

    fn validate(&self, values: &V) -> Result<O, Issues> {
        self(values)
    }
}

/// Sends what was filled in. It is a plain future: the library has no runtime of
/// its own, and whatever the application has can run it.
pub trait Mutation<V> {
    /// Why it was not taken.
    type Error;

    /// Sends it.
    fn send(&self, value: V) -> impl Future<Output = Result<(), Self::Error>>;
}

impl<V, E, R, F> Mutation<V> for F
where
    F: Fn(V) -> R,
    R: Future<Output = Result<(), E>>,
{
    type Error = E;

    fn send(&self, value: V) -> impl Future<Output = Result<(), E>> {
        self(value)
    }
}

/// How far sending it is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Submission<E> {
    /// It was not sent.
    #[default]
    Idle,
    /// It is on its way.
    Submitting,
    /// It was taken.
    Succeeded,
    /// It was not, for what was wrong with the values or for this.
    Failed(Option<E>),
}

/// Which sending an answer is to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ticket(u64);

/// What is to be sent, and the ticket to [`settle`](PrismataForm::settle) with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent<O> {
    /// Which sending it is.
    pub ticket: Ticket,
    /// What the validator made of the values.
    pub value: O,
}

/// A form, as far as it is not the application's own values. `E` is why a
/// server may not take it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrismataForm<E> {
    /// The names of its fields, in the order they are read in.
    fields: Vec<String>,
    submission: Submission<E>,
    issues: Issues,
    submitted: u64,
    current: Option<Ticket>,
    /// The field that is to have the focus, and how often one was.
    asks: (Option<String>, u32),
}

impl<E> PrismataForm<E> {
    /// One with these fields, in the order they are read in. When something is
    /// wrong, the first of them that it is wrong with has the focus.
    pub fn new<N: Into<String>>(fields: impl IntoIterator<Item = N>) -> Self {
        Self {
            fields: fields.into_iter().map(Into::into).collect(),
            submission: Submission::Idle,
            issues: Issues::none(),
            submitted: 0,
            current: None,
            asks: (None, 0),
        }
    }

    /// Checks `values`, and says they are being sent. Nothing where they are
    /// not to be: something is wrong with them, or they are on their way
    /// already, because Enter and the button were pressed together.
    #[must_use = "it says it is being sent, until it is settled"]
    pub fn submit<V, C: Validate<V>>(&mut self, values: &V, check: &C) -> Option<Sent<C::Output>> {
        if self.is_submitting() {
            return None;
        }
        self.submitted = self.submitted.saturating_add(1);
        match check.validate(values) {
            Ok(value) => {
                let ticket = Ticket(self.submitted);
                self.issues = Issues::none();
                self.submission = Submission::Submitting;
                self.current = Some(ticket);
                Some(Sent { ticket, value })
            }
            Err(issues) => {
                self.submission = Submission::Failed(None);
                self.set_issues(issues);
                None
            }
        }
    }

    /// The answer to what was sent. `claims` says what an error means for the
    /// fields, where it knows: "that address is taken" is the same mark on the
    /// same field as a rule's. An answer to a sending that is no longer the
    /// last, because the form was reset, changes nothing.
    pub fn settle(
        &mut self,
        ticket: Ticket,
        answer: Result<(), E>,
        claims: impl FnOnce(&E) -> Option<Issues>,
    ) {
        if self.current != Some(ticket) {
            return;
        }
        self.current = None;
        match answer {
            Ok(()) => {
                self.submission = Submission::Succeeded;
                self.issues = Issues::none();
            }
            Err(error) => {
                let issues = claims(&error).unwrap_or_default();
                self.submission = Submission::Failed(Some(error));
                self.set_issues(issues);
            }
        }
    }

    /// A field was edited. What was wrong with it may not be any more, and it
    /// is not said again while the person puts it right.
    pub fn edited(&mut self, field: &str) {
        self.issues.fields.remove(field);
    }

    /// Says what is wrong from outside, as a second request found it.
    pub fn set_issues(&mut self, issues: Issues) {
        self.issues = issues;
        let first = self
            .fields
            .iter()
            .find(|f| self.issues.fields.contains_key(*f));
        if let Some(first) = first {
            self.asks = (Some(first.clone()), self.asks.1.wrapping_add(1).max(1));
        }
    }

    /// As it was before anything was sent. The values are the application's to
    /// empty.
    pub fn reset(&mut self) {
        self.submission = Submission::Idle;
        self.issues = Issues::none();
        self.current = None;
    }

    /// How far sending it is.
    pub fn submission(&self) -> &Submission<E> {
        &self.submission
    }

    /// Whether it is on its way. Its button is held and shows the ring.
    pub fn is_submitting(&self) -> bool {
        matches!(self.submission, Submission::Submitting)
    }

    /// Whether it was taken.
    pub fn succeeded(&self) -> bool {
        matches!(self.submission, Submission::Succeeded)
    }

    /// How often it was submitted, whatever came of it.
    pub fn submitted(&self) -> u64 {
        self.submitted
    }

    /// What is wrong with a field.
    pub fn issues_of(&self, field: &str) -> &[String] {
        self.issues.fields.get(field).map_or(&[], Vec::as_slice)
    }

    /// What is wrong with no field of its own. A component shows these beside
    /// the button, because nothing else will.
    pub fn overall(&self) -> &[String] {
        &self.issues.form
    }

    /// Whether it failed and nothing says why: then something has to be said,
    /// or it looks as if nothing had happened.
    pub fn failed_silently(&self) -> bool {
        matches!(self.submission, Submission::Failed(_)) && self.issues.is_empty()
    }

    /// The number a field's view passes to
    /// [`asks`](crate::act::Focusable::asks): it is another whenever the field
    /// is to have the focus.
    pub fn asks(&self, field: &str) -> u32 {
        match &self.asks {
            (Some(name), times) if name == field => *times,
            _ => 0,
        }
    }
}

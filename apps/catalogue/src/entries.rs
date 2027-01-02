//! The entries of core's component model, and searching them.

use prismata_core::model::{self, Availability, Component};

/// The systems core's model gives an availability for.
pub const SYSTEMS: [&str; 7] = ["windows", "linux", "macos", "ios", "android", "tv", "web"];

/// One entry of core's component model, as the catalogue lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Core's id for the entry.
    pub id: &'static str,
    /// The entry's display name.
    pub name: &'static str,
    /// Its category, such as `inputs`.
    pub category: &'static str,
    /// Its role, such as `action`.
    pub role: &'static str,
    /// Its states, in core's order.
    pub states: Vec<&'static str>,
    /// Its top-level parts, in drawing order.
    pub parts: Vec<&'static str>,
    /// The motion recipes it names.
    pub motion: Vec<&'static str>,
    /// Its availability on each system of [`SYSTEMS`].
    pub availability: Vec<(&'static str, &'static str)>,
}

impl Entry {
    fn of(component: Component) -> Self {
        let availability = SYSTEMS
            .iter()
            .map(|system| {
                let value = component
                    .availability(system)
                    .map_or("prismata", availability_name);
                (*system, value)
            })
            .collect();
        Self {
            id: component.id(),
            name: component.name(),
            category: component.category(),
            role: component.role().map_or("", |role| role.as_str()),
            states: component.states().map(|state| state.name()).collect(),
            parts: component.parts().map(|part| part.name()).collect(),
            motion: component.motion().collect(),
            availability,
        }
    }

    fn text(&self) -> String {
        format!("{} {} {} {}", self.id, self.name, self.category, self.role).to_lowercase()
    }

    fn matches(&self, words: &[String]) -> bool {
        let text = self.text();
        words.iter().all(|word| text.contains(word))
    }
}

fn availability_name(availability: Availability) -> &'static str {
    match availability {
        Availability::Prismata => "prismata",
        Availability::NativeStyled => "native-styled",
        Availability::NativeSubstitute => "native-substitute",
        Availability::PlatformOnly => "platform-only",
        Availability::NotApplicable => "not-applicable",
    }
}

/// Every entry of core's component model, in core's order.
#[must_use]
pub fn entries() -> Vec<Entry> {
    model::components().map(Entry::of).collect()
}

/// The indices of the entries that match every word of `query`, in the order
/// of `entries`. An empty query matches every entry.
#[must_use]
pub fn search(entries: &[Entry], query: &str) -> Vec<usize> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.matches(&words))
        .map(|(at, _)| at)
        .collect()
}

//! What a thing is, as a person who hears it needs to know.

use accesskit::Role as Node;
use prismata_core::model::Role;

/// What a field takes. The keyboard a phone brings up is by this too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Takes {
    /// Words on one line.
    #[default]
    Words,
    /// Words on as many lines as there are.
    Paragraphs,
    /// Something to look for.
    Search,
    /// A number.
    Number,
    /// A password: it is never told to anyone.
    Password,
    /// An e-mail address.
    Email,
    /// A telephone number.
    Phone,
    /// A web address.
    Address,
    /// A date.
    Date,
    /// A time of day.
    Time,
}

/// What a thing is.
///
/// Core's model has twelve roles, and each system's register says what one is
/// there. A role is too wide to be read aloud: a checkbox and a list are both a
/// choice. So this is finer, and [`model`](Self::model) is the role it is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Is {
    /// It does something when it is pressed.
    Button,
    /// A button that stays as it was pressed.
    ToggleButton,
    /// It is on or off.
    Switch,
    /// It is chosen or not, whatever is chosen beside it.
    Checkbox,
    /// One of several, of which one is chosen.
    Radio,
    /// Those several.
    RadioGroup,
    /// A list to choose from.
    Options,
    /// One of what can be chosen from a list.
    Choice,
    /// A field that opens a list to choose from.
    Select,
    /// A value on a track.
    Slider,
    /// A number with more and less.
    Stepper,
    /// What is between two parts, and makes one larger.
    Divider,
    /// It goes to another place.
    Link,
    /// Several tabs.
    Tabs,
    /// One of them.
    Tab,
    /// What a tab shows.
    TabPanel,
    /// Things to do, that opened.
    Menu,
    /// One of them.
    MenuItem,
    /// A bar of menus.
    MenuBar,
    /// Things that hold others, and open.
    Branches,
    /// One of them.
    Branch,
    /// It asks something, or holds a task of its own.
    Dialog,
    /// A dialog about something that went wrong or cannot be undone.
    Warning,
    /// Words about what the pointer is on.
    Tooltip,
    /// A small part that floats, and is none of these.
    Popover,
    /// It says how something is, and is read when it changes.
    Status,
    /// It says what cannot wait.
    Alert,
    /// How far something has come.
    Progress,
    /// How much there is of something.
    Meter,
    /// Words.
    Text,
    /// What is under it is about this. The outermost is 1.
    Heading(u8),
    /// A picture.
    Image,
    /// Video, with what it is played by.
    Video,
    /// Sound, with what it is played by.
    Audio,
    /// Data that is drawn.
    Chart,
    /// Several things that belong together.
    Group,
    /// Fields that are sent together.
    Form,
    /// Buttons for one thing.
    Toolbar,
    /// What the screen is for.
    Main,
    /// Ways to other places.
    Navigation,
    /// Where to look for something.
    Search,
    /// Things one after another.
    List,
    /// One of them.
    Row,
    /// Rows and columns.
    Table,
    /// A row of it.
    TableRow,
    /// One place in it.
    Cell,
    /// What a column is of.
    ColumnHeader,
    /// What a row is of.
    RowHeader,
    /// It takes typed text.
    Field(Takes),
}

/// What becomes of the words and pictures a thing holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Holds {
    /// They are what it is called, and are not read again by themselves.
    Name,
    /// They are what it is set to.
    Value,
    /// They are how it is drawn, and it has a name of its own.
    Drawing,
    /// They are read one by one.
    Things,
}

impl Is {
    /// Every one there is, a heading and each field with it.
    pub const ALL: [Self; 58] = [
        Self::Button,
        Self::ToggleButton,
        Self::Switch,
        Self::Checkbox,
        Self::Radio,
        Self::RadioGroup,
        Self::Options,
        Self::Choice,
        Self::Select,
        Self::Slider,
        Self::Stepper,
        Self::Divider,
        Self::Link,
        Self::Tabs,
        Self::Tab,
        Self::TabPanel,
        Self::Menu,
        Self::MenuItem,
        Self::MenuBar,
        Self::Branches,
        Self::Branch,
        Self::Dialog,
        Self::Warning,
        Self::Tooltip,
        Self::Popover,
        Self::Status,
        Self::Alert,
        Self::Progress,
        Self::Meter,
        Self::Text,
        Self::Heading(1),
        Self::Image,
        Self::Video,
        Self::Audio,
        Self::Chart,
        Self::Group,
        Self::Form,
        Self::Toolbar,
        Self::Main,
        Self::Navigation,
        Self::Search,
        Self::List,
        Self::Row,
        Self::Table,
        Self::TableRow,
        Self::Cell,
        Self::ColumnHeader,
        Self::RowHeader,
        Self::Field(Takes::Words),
        Self::Field(Takes::Paragraphs),
        Self::Field(Takes::Search),
        Self::Field(Takes::Number),
        Self::Field(Takes::Password),
        Self::Field(Takes::Email),
        Self::Field(Takes::Phone),
        Self::Field(Takes::Address),
        Self::Field(Takes::Date),
        Self::Field(Takes::Time),
    ];

    /// The role of core's model that it is of. What a system makes of that role
    /// was ruled by Meridian (P3-1).
    #[must_use]
    pub fn model(self) -> Role {
        match self {
            Self::Button | Self::MenuItem => Role::Action,
            Self::ToggleButton | Self::Switch => Role::Toggle,
            Self::Field(_) => Role::TextEntry,
            Self::Checkbox
            | Self::Radio
            | Self::RadioGroup
            | Self::Options
            | Self::Choice
            | Self::Select => Role::Choice,
            Self::Slider | Self::Stepper | Self::Divider => Role::Range,
            Self::Link
            | Self::Tabs
            | Self::Tab
            | Self::TabPanel
            | Self::MenuBar
            | Self::Branches
            | Self::Branch
            | Self::Navigation => Role::Navigation,
            Self::Status | Self::Alert | Self::Progress | Self::Meter => Role::Status,
            Self::Group | Self::Form | Self::Toolbar | Self::Main | Self::Search => Role::Container,
            Self::Menu | Self::Dialog | Self::Warning | Self::Tooltip | Self::Popover => {
                Role::Overlay
            }
            Self::Image | Self::Video | Self::Audio => Role::Media,
            Self::Chart => Role::Chart,
            Self::Text
            | Self::Heading(_)
            | Self::List
            | Self::Row
            | Self::Table
            | Self::TableRow
            | Self::Cell
            | Self::ColumnHeader
            | Self::RowHeader => Role::Display,
        }
    }

    /// What the systems' adapters know it as.
    #[must_use]
    pub fn node(self) -> Node {
        match self {
            // Pressed or not is a state of a button.
            Self::Button | Self::ToggleButton => Node::Button,
            Self::Switch => Node::Switch,
            Self::Checkbox => Node::CheckBox,
            Self::Radio => Node::RadioButton,
            Self::RadioGroup => Node::RadioGroup,
            Self::Options => Node::ListBox,
            Self::Choice => Node::ListBoxOption,
            Self::Select => Node::ComboBox,
            Self::Slider => Node::Slider,
            Self::Stepper => Node::SpinButton,
            Self::Divider => Node::Splitter,
            Self::Link => Node::Link,
            Self::Tabs => Node::TabList,
            Self::Tab => Node::Tab,
            Self::TabPanel => Node::TabPanel,
            Self::Menu => Node::Menu,
            Self::MenuItem => Node::MenuItem,
            Self::MenuBar => Node::MenuBar,
            Self::Branches => Node::Tree,
            Self::Branch => Node::TreeItem,
            Self::Dialog => Node::Dialog,
            Self::Warning => Node::AlertDialog,
            Self::Tooltip => Node::Tooltip,
            Self::Popover | Self::Group => Node::Group,
            Self::Status => Node::Status,
            Self::Alert => Node::Alert,
            Self::Progress => Node::ProgressIndicator,
            Self::Meter => Node::Meter,
            Self::Text => Node::Label,
            Self::Heading(_) => Node::Heading,
            // A chart is a picture whose name says what it shows (P3-1).
            Self::Image | Self::Chart => Node::Image,
            Self::Video => Node::Video,
            Self::Audio => Node::Audio,
            Self::Form => Node::Form,
            Self::Toolbar => Node::Toolbar,
            Self::Main => Node::Main,
            Self::Navigation => Node::Navigation,
            Self::Search => Node::Search,
            Self::List => Node::List,
            Self::Row => Node::ListItem,
            Self::Table => Node::Table,
            Self::TableRow => Node::Row,
            Self::Cell => Node::Cell,
            Self::ColumnHeader => Node::ColumnHeader,
            Self::RowHeader => Node::RowHeader,
            Self::Field(takes) => match takes {
                Takes::Words => Node::TextInput,
                Takes::Paragraphs => Node::MultilineTextInput,
                Takes::Search => Node::SearchInput,
                Takes::Number => Node::NumberInput,
                Takes::Password => Node::PasswordInput,
                Takes::Email => Node::EmailInput,
                Takes::Phone => Node::PhoneNumberInput,
                Takes::Address => Node::UrlInput,
                Takes::Date => Node::DateInput,
                Takes::Time => Node::TimeInput,
            },
        }
    }

    /// What becomes of the words and pictures it holds.
    #[must_use]
    pub fn holds(self) -> Holds {
        match self {
            Self::Button
            | Self::ToggleButton
            | Self::Switch
            | Self::Checkbox
            | Self::Radio
            | Self::Choice
            | Self::Link
            | Self::Tab
            | Self::MenuItem
            | Self::Branch
            | Self::Tooltip
            | Self::Status
            | Self::Alert
            | Self::Text
            | Self::Heading(_)
            | Self::Row
            | Self::Cell
            | Self::ColumnHeader
            | Self::RowHeader => Holds::Name,
            Self::Select | Self::Field(_) => Holds::Value,
            Self::Slider
            | Self::Stepper
            | Self::Divider
            | Self::Progress
            | Self::Meter
            | Self::Image
            | Self::Chart => Holds::Drawing,
            _ => Holds::Things,
        }
    }

    /// Whether it says nothing to a person who only hears it, where it has no
    /// name.
    #[must_use]
    pub fn needs_name(self) -> bool {
        match self.holds() {
            // An empty place in a table is one, and a status may have nothing
            // to say yet.
            Holds::Name => !matches!(
                self,
                Self::Status
                    | Self::Alert
                    | Self::Text
                    | Self::Row
                    | Self::Cell
                    | Self::ColumnHeader
                    | Self::RowHeader
            ),
            Holds::Value | Holds::Drawing => true,
            Holds::Things => matches!(
                self,
                Self::Dialog | Self::Warning | Self::RadioGroup | Self::Video | Self::Audio
            ),
        }
    }

    /// Whether it is one of several, whose place among them is said.
    #[must_use]
    pub fn is_one_of(self) -> Option<&'static [Self]> {
        Some(match self {
            Self::Choice => &[Self::Options],
            Self::Row => &[Self::List],
            Self::Tab => &[Self::Tabs],
            Self::Radio => &[Self::RadioGroup],
            Self::MenuItem => &[Self::Menu, Self::MenuBar],
            Self::Branch => &[Self::Branches],
            _ => return None,
        })
    }
}

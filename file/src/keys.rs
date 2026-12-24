/// The keys a tb file is known to use
pub struct Keys;

impl Keys {
    /// the keys of the file settings, `@.key: value`
    pub const FILE: [&'static str; 7] = ["primary", "interval", "subset", "duration", "zone", "column", "locale"];

    /// the keys of a query
    pub const QUERY: [&'static str; 3] = ["label", "color", "note"];
}

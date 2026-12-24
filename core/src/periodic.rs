/// occurrences at origin + k * every, lasting `lasts`, for k from `first` to `last`
#[derive(Clone, Copy, Debug)]
pub struct Periodic {
    pub origin: i64,
    pub every: i64,
    pub lasts: i64,
    pub first: Option<i64>,
    pub last: Option<i64>,
}

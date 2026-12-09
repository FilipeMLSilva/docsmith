use std::fmt;

pub struct Price {
    pub cents: u64,
}

impl fmt::Display for Price {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{:02}", self.cents / 100, self.cents % 100)
    }
}

pub fn parse_price(text: &str) -> Option<Price> {
    text.parse::<u64>().ok().map(|cents| Price { cents })
}

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use std::fmt::{Display, Formatter};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(pub u128);

impl Id {
    pub fn fresh() -> Self {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).expect("Windows gives random numbers");
        Self(u128::from_be_bytes(bytes))
    }

    pub fn read(text: &str) -> Option<Self> {
        let fine = text.len() == 32 && text.bytes().all(|letter| matches!(letter, b'0'..=b'9' | b'a'..=b'f'));
        fine.then(|| u128::from_str_radix(text, 16).ok().map(Self)).flatten()
    }

    pub fn is_none(self) -> bool {
        self.0 == 0
    }

    pub fn is_old(self) -> bool {
        self.0 <= u128::from(u64::MAX)
    }

    pub fn short(self) -> u64 {
        self.0 as u64
    }
}

impl Display for Id {
    fn fmt(&self, out: &mut Formatter<'_>) -> std::fmt::Result {
        write!(out, "{:032x}", self.0)
    }
}

impl From<u64> for Id {
    fn from(number: u64) -> Self {
        Self(number.into())
    }
}

impl Serialize for Id {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        out.collect_str(self)
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    Number(u64),
    Text(String),
}

impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        match Written::deserialize(from)? {
            Written::Number(number) => Ok(number.into()),
            Written::Text(text) => Self::read(&text).ok_or_else(|| D::Error::custom("not an id")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_old_numbers_and_new_ids() {
        let new = Id::fresh();
        assert!(!new.is_old() && new != Id::fresh());
        assert_eq!(serde_json::from_str::<Id>(&serde_json::to_string(&new).unwrap()).unwrap(), new);
        assert_eq!(serde_json::from_str::<Id>("7").unwrap(), Id(7));
        assert!(Id(7).is_old() && Id(7).to_string().len() == 32);
        assert!(serde_json::from_str::<Id>("\"7\"").is_err());
    }
}

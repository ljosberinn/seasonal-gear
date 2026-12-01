use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

/// Game versions served from a season gear dataset. WoW Forever has its own catalog and isn't one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GameVersion {
    Retail,
    Ptr,
}

impl GameVersion {
    pub const ALL: [Self; 2] = [Self::Retail, Self::Ptr];

    /// The URL segment that prefixes the version's pages.
    pub const fn value(self) -> &'static str {
        match self {
            Self::Retail => "retail",
            Self::Ptr => "ptr",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Retail => "Retail",
            Self::Ptr => "PTR",
        }
    }

    pub const fn icon(self) -> &'static str {
        "retail.webp"
    }
}

impl Serialize for GameVersion {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut version = serializer.serialize_struct("GameVersion", 3)?;
        version.serialize_field("value", self.value())?;
        version.serialize_field("label", self.label())?;
        version.serialize_field("icon", self.icon())?;
        version.end()
    }
}

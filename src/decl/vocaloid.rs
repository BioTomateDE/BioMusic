use serde::Deserialize;
use serde::Serialize;

// I just put the most popular ones here. Feel free to expand it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum Vocaloid {
    // VOCALOID 1
    Kaito,
    Meiko,

    // VOCALOID 2
    Gumi,
    Miku,
    Rin,
    Len,
    Luka,
    KaaiYuki,

    // VOCALOID 3
    #[serde(rename = "vflower")]
    VFlower,

    // VOCALOID 4
    Una,

    // UTAU
    ReiAdachi,
    Teto,

    // SynthV
    YiXi,

    // CeVIO
    Kafu,

    // Fanloid
    Neru,
}

impl Vocaloid {
    pub const fn _full_name(self) -> &'static str {
        match self {
            Self::Kaito => "KAITO",
            Self::Meiko => "MEIKO",
            Self::Gumi => "GUMI",
            Self::Miku => "Hatsune Miku",
            Self::Rin => "Kagamine Rin",
            Self::Len => "Kagamine Len",
            Self::Luka => "Megurine Luka",
            Self::KaaiYuki => "Kaai Yuki",
            Self::VFlower => "VFlower", // not canonical spelling but idc
            Self::Una => "Otomachi Una",
            Self::ReiAdachi => "Adachi Rei",
            Self::Teto => "Kasane Teto",
            Self::YiXi => "Yi Xi",
            Self::Kafu => "KAFU",
            Self::Neru => "Akita Neru",
        }
    }
}

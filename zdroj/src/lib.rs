//! ZeroView – společné jádro: přečtení obrázku a jeho převod na hotové body.
pub mod color;
pub mod decode;
pub mod heif;
pub mod misc;
pub mod picture;
pub mod raw;
pub mod svg;
#[cfg(feature = "desktop")]
pub mod pack;
#[cfg(feature = "desktop")]
pub mod register;
#[cfg(feature = "desktop")]
pub mod update;
#[cfg(feature = "desktop")]
pub mod view;

pub const VERSION: &str = match option_env!("ZV_VERSION") { Some(v) => v, None => env!("CARGO_PKG_VERSION") };

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Missing,
    Unreadable,
    Unknown,
    Damaged,
    TooBig,
    Empty,
    NoPreview,
    NoLibrary,
}
impl Error {
    pub fn text(&self) -> &'static str {
        match self {
            Error::Missing => "Soubor už tu není.",
            Error::Unreadable => "Soubor se nepodařilo přečíst.",
            Error::Unknown => "Tenhle druh souboru neumím otevřít.",
            Error::Damaged => "Obrázek je poškozený, nejde otevřít.",
            Error::TooBig => "Obrázek je na tenhle počítač moc velký.",
            Error::Empty => "Soubor je prázdný.",
            Error::NoPreview => "V téhle fotce z foťáku chybí náhled, neumím ji otevřít.",
            Error::NoLibrary => "Chybí část programu, nainstaluj ZeroView znovu.",
        }
    }
}
pub type Result<T> = std::result::Result<T, Error>;

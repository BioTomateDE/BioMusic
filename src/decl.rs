use crate::ident::Ident;
use anyhow::Context;
use serde::Deserialize;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::borrow::Cow;
use std::fmt::Debug;
use std::io::ErrorKind;
use std::path::Path;
use std::path::PathBuf;

pub mod artist;
pub mod game;
pub mod song;
pub mod vocaloid;

pub trait ResourceType: DeserializeOwned + Serialize + Clone + Debug + PartialEq {
    const NAME: &str;

    fn dir_path(root_dir: &Path) -> PathBuf {
        root_dir.join(Self::NAME.to_owned() + "s")
    }
}

/// A reference to a resource `T` using an identifier, or an inline declaration of `T`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Resource<T: ResourceType> {
    /// Reference to a resource `T` defined in another file.
    Ref(Ident),

    /// Declaration right here.
    Decl(T),
}

impl<T: ResourceType> Resource<T> {
    pub fn resolve<'a>(&'a self, root_dir: &Path) -> anyhow::Result<Cow<'a, T>> {
        let ident = match self {
            Self::Ref(ident) => ident,
            Self::Decl(decl) => return Ok(Cow::Borrowed(decl)),
        };
        let path = get_path::<T>(ident, root_dir);
        let decl: T = crate::io::read_toml_file(&path).context("reading toml file")?;
        Ok(Cow::Owned(decl))
    }

    pub fn validate(&self, root_dir: &Path) -> anyhow::Result<()> {
        let Self::Ref(ident) = self else { return Ok(()) };
        validate_resource::<T>(ident, root_dir)
    }
}

pub fn validate_resource<T: ResourceType>(ident: &Ident, root_dir: &Path) -> anyhow::Result<()> {
    let path = get_path::<T>(ident, root_dir);
    let Err(e) = path.metadata() else { return Ok(()) };
    if e.kind() == ErrorKind::NotFound && path.parent().unwrap().exists() {
        anyhow::bail!("Dangling {} reference `{ident}`", T::NAME);
    }
    // some weird error; actually print it
    Err(anyhow::Error::new(e).context(format!(
        "Could not resolve {} reference at `{}`",
        T::NAME,
        path.display(),
    )))
}

fn get_path<T: ResourceType>(ident: &Ident, root_dir: &Path) -> PathBuf {
    T::dir_path(root_dir).join(ident.as_string()).with_extension("toml")
}

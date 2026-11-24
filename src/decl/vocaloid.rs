use serde::Deserialize;
use serde::Serialize;

use crate::list::List;

pub type Vocaloid = super::Resource<VocaloidDecl>;
impl super::ResourceType for VocaloidDecl {
    const NAME: &str = "vocaloid";
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VocaloidDecl {
    pub name: String,

    #[serde(skip_serializing_if = "List::is_empty")]
    pub aka: List<String>,
}

use crate::game::data::BodyType;

#[derive(PartialEq, Eq, Hash)]
pub enum ModelName {
    Object(String),
    Body(String),
    Head(String),
    _Misc(String),
    BodyDefinition(String, BodyType),
}

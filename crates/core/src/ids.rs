//! Identifiers shared by every layer.

/// An entity's network id, Java's `Entity.entityId`. The server hands them out; the client and the protocol only ever
/// refer to entities by it. Code that held a Java `Entity` reference to another entity holds one of these and looks
/// the entity up when it needs it (docs/PORTING.md, "References between objects").
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntityId(pub i32);

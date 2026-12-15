//! Domain types and pure business rules. Nothing in here touches the database.

pub mod actor;
pub mod attachment;
pub mod collab;
pub mod project;
pub mod task;
pub mod token;
pub mod user;

pub use actor::{Actor, ActorKind};
pub use user::{Role, User, UserBrief};

use serde::{Deserialize, Serialize};
use shared_kernel::value_object::id::ID;

pub const USER_CREATED_SUBJECT: &str = "vsa.user.created";
pub const USER_LOGGED_IN_SUBJECT: &str = "vsa.user.logged_in";

#[derive(Debug, Serialize, Deserialize)]
pub struct UserCreatedEvent {
    pub id: ID,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UserLoggedInEvent {
    pub id: ID,
}

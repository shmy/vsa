use std::ops::Deref;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TokenRealm {
    User,
    Manager,
}

impl Deref for TokenRealm {
    type Target = str;
    fn deref(&self) -> &Self::Target {
        match self {
            TokenRealm::User => "user",
            TokenRealm::Manager => "manager",
        }
    }
}

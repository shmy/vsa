use crate::TokenHelper;
use std::fmt::Debug;

#[derive(Clone)]
pub struct TokenBundle {
    user: TokenHelper,
    manager: TokenHelper,
}

impl Debug for TokenBundle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TokenBundle").finish()
    }
}

impl TokenBundle {
    pub fn new(user: TokenHelper, manager: TokenHelper) -> Self {
        Self { user, manager }
    }

    pub fn user(&self) -> &TokenHelper {
        &self.user
    }

    pub fn manager(&self) -> &TokenHelper {
        &self.manager
    }
}

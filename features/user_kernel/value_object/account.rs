use std::ops::Deref;

use rootcause::Result;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validify::{Modify, Validate};

const MAX_ACCOUNT_LEN: usize = 32;

/// 账号
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[schema(value_type = String, example = "alice")]
#[serde(transparent)]
pub struct Account(String);

impl Account {
    pub fn try_new(account: &str) -> Result<Self> {
        let mut instance = Self(account.to_owned());
        instance.modify();
        instance.validate()?;
        Ok(instance)
    }
}

impl Modify for Account {
    fn modify(&mut self) {
        self.0 = self.0.trim().to_string();
    }
}

impl Validate for Account {
    fn validate(&self) -> std::result::Result<(), validify::ValidationErrors> {
        let mut errors = validify::ValidationErrors::new();
        if self.0.chars().count() < 4 {
            errors.add(validify::field_err!(
                "too_short",
                "user_account_too_short",
                "account"
            ));
        }
        if self.0.chars().count() > MAX_ACCOUNT_LEN {
            errors.add(validify::field_err!(
                "too_long",
                "user_account_too_long",
                "account"
            ));
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

impl Deref for Account {
    type Target = String;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_try_new_valid() {
        let account = Account::try_new("alice").unwrap();
        assert_eq!(&*account, "alice");
    }

    #[test]
    fn test_try_new_trims_whitespace() {
        let account = Account::try_new("  alice  ").unwrap();
        assert_eq!(&*account, "alice");
    }

    #[test]
    fn test_try_new_empty() {
        let err = Account::try_new("").unwrap_err();
        assert!(err.to_string().contains("user_account_too_short"));
    }

    #[test]
    fn test_try_new_whitespace_only() {
        let err = Account::try_new("   ").unwrap_err();
        assert!(err.to_string().contains("user_account_too_short"));
    }

    #[test]
    fn test_try_new_exact_max_len() {
        let s = "a".repeat(MAX_ACCOUNT_LEN);
        assert!(Account::try_new(&s).is_ok());
    }

    #[test]
    fn test_try_new_too_long() {
        let s = "a".repeat(MAX_ACCOUNT_LEN + 1);
        let err = Account::try_new(&s).unwrap_err();
        assert!(err.to_string().contains("user_account_too_long"));
    }
}

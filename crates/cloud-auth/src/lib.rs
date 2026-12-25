//! OIDC Authorization Code + PKCE and native credential storage.
//!
//! Identity providers issue and verify tokens. Cloud never implements password
//! authentication itself. The OIDC provider metadata/discovery and ID-token
//! signature/issuer/audience/nonce validation must be completed by the caller
//! with the provider's published signing keys before a session is trusted.

use openidconnect::{CsrfToken, Nonce, PkceCodeChallenge, PkceCodeVerifier};
use thiserror::Error;
use zeroize::Zeroize;

const KEYRING_SERVICE: &str = "com.zycerope.cloud";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorizationParameters {
    pub state: String,
    pub nonce: String,
    pub code_challenge: String,
    pub code_challenge_method: &'static str,
}

pub struct LoginAttempt {
    state: CsrfToken,
    nonce: Nonce,
    verifier: PkceCodeVerifier,
}

pub struct VerifiedCallback {
    pub code_verifier: String,
    pub nonce: String,
}

impl Drop for VerifiedCallback {
    fn drop(&mut self) {
        self.code_verifier.zeroize();
        self.nonce.zeroize();
    }
}

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("OIDC callback state did not match the pending login")]
    StateMismatch,
    #[error("account identifier must not be empty or contain control characters")]
    InvalidAccountId,
    #[error("native credential store error: {0}")]
    CredentialStore(#[from] keyring::Error),
    #[error("account credentials were not found in the native credential store")]
    CredentialsMissing,
}

pub struct SessionCredentials {
    pub access_token: String,
    pub refresh_token: Option<String>,
}

impl Drop for SessionCredentials {
    fn drop(&mut self) {
        self.access_token.zeroize();
        if let Some(token) = &mut self.refresh_token {
            token.zeroize();
        }
    }
}

/// Keeps bearer tokens outside SQLite and ordinary configuration files.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemCredentialStore;

impl LoginAttempt {
    pub fn begin() -> (Self, AuthorizationParameters) {
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let state = CsrfToken::new_random();
        let nonce = Nonce::new_random();
        let parameters = AuthorizationParameters {
            state: state.secret().to_owned(),
            nonce: nonce.secret().to_owned(),
            code_challenge: challenge.as_str().to_owned(),
            code_challenge_method: "S256",
        };
        (
            Self {
                state,
                nonce,
                verifier,
            },
            parameters,
        )
    }

    /// A callback is not accepted until its one-time state value matches.
    /// The returned nonce must be checked against the validated OIDC ID token.
    pub fn verify_callback(self, returned_state: &str) -> Result<VerifiedCallback, AuthError> {
        if self.state.secret() != returned_state {
            return Err(AuthError::StateMismatch);
        }
        Ok(VerifiedCallback {
            code_verifier: self.verifier.secret().to_owned(),
            nonce: self.nonce.secret().to_owned(),
        })
    }
}

impl SystemCredentialStore {
    pub fn save(
        &self,
        account_id: &str,
        credentials: &SessionCredentials,
    ) -> Result<(), AuthError> {
        validate_account_id(account_id)?;
        self.entry(account_id, "access")?
            .set_password(&credentials.access_token)?;
        match &credentials.refresh_token {
            Some(token) => self.entry(account_id, "refresh")?.set_password(token)?,
            None => {
                let _ = self.entry(account_id, "refresh")?.delete_credential();
            }
        }
        Ok(())
    }

    pub fn load(&self, account_id: &str) -> Result<SessionCredentials, AuthError> {
        validate_account_id(account_id)?;
        let access_token = self
            .entry(account_id, "access")?
            .get_password()
            .map_err(|error| match error {
                keyring::Error::NoEntry => AuthError::CredentialsMissing,
                other => AuthError::CredentialStore(other),
            })?;
        let refresh_token = match self.entry(account_id, "refresh")?.get_password() {
            Ok(token) => Some(token),
            Err(keyring::Error::NoEntry) => None,
            Err(error) => return Err(AuthError::CredentialStore(error)),
        };
        Ok(SessionCredentials {
            access_token,
            refresh_token,
        })
    }

    pub fn remove(&self, account_id: &str) -> Result<(), AuthError> {
        validate_account_id(account_id)?;
        for label in ["access", "refresh"] {
            match self.entry(account_id, label)?.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => {}
                Err(error) => return Err(AuthError::CredentialStore(error)),
            }
        }
        Ok(())
    }

    fn entry(&self, account_id: &str, label: &str) -> Result<keyring::Entry, AuthError> {
        let username = format!("{account_id}:{label}");
        Ok(keyring::Entry::new(KEYRING_SERVICE, &username)?)
    }
}

fn validate_account_id(account_id: &str) -> Result<(), AuthError> {
    if account_id.is_empty() || account_id.chars().any(char::is_control) {
        return Err(AuthError::InvalidAccountId);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_login_attempt_requires_the_matching_state() {
        let (attempt, parameters) = LoginAttempt::begin();
        assert_eq!(parameters.code_challenge_method, "S256");
        assert!(!parameters.code_challenge.is_empty());
        assert!(matches!(
            attempt.verify_callback("attacker-controlled-state"),
            Err(AuthError::StateMismatch)
        ));
    }

    #[test]
    fn pkce_login_attempt_returns_verifier_only_after_state_validation() {
        let (attempt, parameters) = LoginAttempt::begin();
        let proof = attempt
            .verify_callback(&parameters.state)
            .expect("matching state");
        assert!(!proof.code_verifier.is_empty());
        assert_eq!(proof.nonce, parameters.nonce);
    }

    #[test]
    fn account_ids_reject_control_characters() {
        assert!(validate_account_id("account-01").is_ok());
        assert!(matches!(
            validate_account_id("account\n01"),
            Err(AuthError::InvalidAccountId)
        ));
    }
}

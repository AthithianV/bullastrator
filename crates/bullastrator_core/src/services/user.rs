use anyhow::{Context, Result, bail};
use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
};
use bullastrator_storage::{
    models::{Session, User, WorkspacePermissionError},
    repositories::UserRepository,
};
use chrono::{Duration, Utc};
use rand::rngs::OsRng;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::models::user::{
    AuthResponse, CreateUserRequest, LoginRequest, PasswordSetupGrant, RegisterRequest,
};

const SESSION_TTL_DAYS: i64 = 30;
/// How long an admin-issued password setup link stays valid.
const PASSWORD_SETUP_TTL_DAYS: i64 = 7;
pub const DEFAULT_DESKTOP_USER_EMAIL: &str = "desktop@bullastrator.local";

#[derive(Clone)]
pub struct UserService {
    repository: UserRepository,
}

impl UserService {
    pub fn new(repository: UserRepository) -> Self {
        Self { repository }
    }

    pub async fn ensure_default_user(&self) -> Result<User> {
        if let Some(user) = self
            .repository
            .find_by_email(DEFAULT_DESKTOP_USER_EMAIL)
            .await?
        {
            return Ok(user);
        }

        self.repository
            .create_default_user("Bullastrator Desktop", DEFAULT_DESKTOP_USER_EMAIL)
            .await
    }

    #[tracing::instrument(skip(self, request), err)]
    pub async fn register(&self, request: RegisterRequest) -> Result<AuthResponse> {
        tracing::info!("registering user");
        // Self-service registration exists only to bootstrap the very first account,
        // which becomes global admin. Everyone after that is created by an admin.
        if self.repository.has_any_user().await? {
            bail!(
                "Registration is closed. Ask a Bullastrator administrator to create your account."
            );
        }
        let name = request.name.trim();
        let email = normalize_email(&request.email)?;
        validate_password(&request.password)?;
        if name.is_empty() {
            bail!("Name cannot be empty");
        }
        if self.repository.find_by_email(&email).await?.is_some() {
            bail!("An account with this email already exists");
        }

        let password_hash = hash_password(&request.password)?;
        let user = self
            .repository
            .register(name, &email, &password_hash)
            .await?;
        self.create_auth_response(user).await
    }

    #[tracing::instrument(skip(self, request), err)]
    pub async fn login(&self, request: LoginRequest) -> Result<AuthResponse> {
        tracing::info!("authenticating user");
        let email = normalize_email(&request.email)?;
        let user = self
            .repository
            .find_by_email(&email)
            .await?
            .context("Invalid email or password")?;
        let password_hash = user
            .password_hash
            .as_deref()
            .context("Invalid email or password")?;
        let parsed_hash = PasswordHash::new(password_hash)
            .map_err(|_| anyhow::anyhow!("Invalid stored password hash"))?;
        Argon2::default()
            .verify_password(request.password.as_bytes(), &parsed_hash)
            .map_err(|_| anyhow::anyhow!("Invalid email or password"))?;
        self.create_auth_response(user).await
    }

    #[tracing::instrument(skip(self, token), err)]
    pub async fn logout(&self, token: &str) -> Result<bool> {
        tracing::info!("logging out user");
        if token.trim().is_empty() {
            return Ok(false);
        }
        self.repository.revoke_session(&hash_token(token)).await
    }

    async fn create_auth_response(&self, user: User) -> Result<AuthResponse> {
        let token = Uuid::new_v4().to_string();
        let now = Utc::now().naive_utc();
        let expires_at = now + Duration::days(SESSION_TTL_DAYS);
        self.repository
            .create_session(&Session {
                id: Uuid::new_v4().to_string(),
                user_id: user.id.clone(),
                token_hash: hash_token(&token),
                expires_at,
                revoked_at: None,
                created_at: now,
            })
            .await?;
        Ok(AuthResponse {
            user,
            token,
            expires_at,
        })
    }

    pub async fn get_user_id(&self, token: &str) -> Result<Option<String>> {
        self.repository.get_user_id(&hash_token(token)).await
    }

    pub async fn get_session_user(&self, token: &str) -> Result<Option<(String, String)>> {
        self.repository.get_session_user(&hash_token(token)).await
    }

    pub async fn list_all_users(&self) -> Result<Vec<User>> {
        self.repository.list_all().await
    }

    pub async fn is_global_admin(&self, user_id: &str) -> Result<bool> {
        self.repository.is_global_admin(user_id).await
    }

    /// True while no account exists yet, i.e. while `register` would be accepted.
    pub async fn registration_is_open(&self) -> Result<bool> {
        Ok(!self.repository.has_any_user().await?)
    }

    /// Create an account on an admin's behalf. The account has no password; the returned
    /// setup token is the only way to give it one, and it is shown exactly once.
    #[tracing::instrument(skip(self, request), fields(actor_user_id = %actor_user_id), err)]
    pub async fn create_user(
        &self,
        actor_user_id: &str,
        request: CreateUserRequest,
    ) -> Result<PasswordSetupGrant> {
        if !self.is_global_admin(actor_user_id).await? {
            return Err(
                WorkspacePermissionError::Denied("Global Admin role required".into()).into(),
            );
        }

        let name = request.name.trim();
        if name.is_empty() {
            bail!("Name cannot be empty");
        }
        let email = normalize_email(&request.email)?;
        if self.repository.find_by_email(&email).await?.is_some() {
            bail!("An account with this email already exists");
        }
        let role = request.role.as_deref().unwrap_or("USER");

        let user = self
            .repository
            .create_without_password(name, &email, role)
            .await?;
        self.issue_setup_token(&user, Some(actor_user_id)).await
    }

    /// Issue a fresh setup link for an existing account, for when the first one was lost
    /// or expired. This also invalidates the previous link.
    #[tracing::instrument(skip(self), fields(actor_user_id = %actor_user_id, target_user_id = %target_user_id), err)]
    pub async fn reissue_password_setup_token(
        &self,
        actor_user_id: &str,
        target_user_id: &str,
    ) -> Result<PasswordSetupGrant> {
        if !self.is_global_admin(actor_user_id).await? {
            return Err(
                WorkspacePermissionError::Denied("Global Admin role required".into()).into(),
            );
        }
        let user = self
            .repository
            .find_by_id(target_user_id)
            .await?
            .context("User was not found")?;
        self.issue_setup_token(&user, Some(actor_user_id)).await
    }

    async fn issue_setup_token(
        &self,
        user: &User,
        created_by: Option<&str>,
    ) -> Result<PasswordSetupGrant> {
        let token = Uuid::new_v4().to_string();
        let expires_at = Utc::now().naive_utc() + Duration::days(PASSWORD_SETUP_TTL_DAYS);
        self.repository
            .create_password_setup_token(&user.id, &hash_token(&token), expires_at, created_by)
            .await?;
        Ok(PasswordSetupGrant {
            user: user.clone(),
            setup_token: token,
            expires_at,
        })
    }

    /// Redeem a setup token and sign the user in. Public: the token is the credential.
    #[tracing::instrument(skip(self, token, password), err)]
    pub async fn set_password_with_token(
        &self,
        token: &str,
        password: &str,
    ) -> Result<AuthResponse> {
        validate_password(password)?;
        let password_hash = hash_password(password)?;
        let user = self
            .repository
            .consume_password_setup_token(&hash_token(token), &password_hash)
            .await?;
        self.create_auth_response(user).await
    }

    pub async fn update_global_role(
        &self,
        actor_user_id: &str,
        target_user_id: &str,
        role: &str,
    ) -> Result<User> {
        if !self.is_global_admin(actor_user_id).await? {
            return Err(
                WorkspacePermissionError::Denied("Global Admin role required".into()).into(),
            );
        }
        self.repository.update_role(target_user_id, role).await
    }
}

fn normalize_email(email: &str) -> Result<String> {
    let email = email.trim().to_lowercase();
    if email.is_empty() || !email.contains('@') {
        bail!("A valid email is required");
    }
    Ok(email)
}

fn validate_password(password: &str) -> Result<()> {
    if password.chars().count() < 8 {
        bail!("Password must contain at least 8 characters");
    }
    Ok(())
}

fn hash_password(password: &str) -> Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|error| anyhow::anyhow!("Failed to hash password: {error}"))?
        .to_string())
}

fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

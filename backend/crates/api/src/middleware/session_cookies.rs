//! HTTP-only session cookie construction shared by REST and GraphQL transports.
//! Password verification/JWT issuance do not belong in this module.

use actix_web::cookie::{time::Duration, Cookie, SameSite};
use uuid::Uuid;

use super::csrf::CSRF_COOKIE_NAME;
use super::rbac::JWT_COOKIE_NAME;

/// Create the same JWT/httpOnly + double-submit CSRF cookie pair for both transports.
///
/// The caller owns attaching these to the final HTTP response on successful authentication.
pub fn issue_login_cookies(
    token: &str,
    expires_at: i64,
    is_production: bool,
) -> [Cookie<'static>; 2] {
    let lifetime = Duration::seconds(expires_at - chrono::Utc::now().timestamp());
    let jwt_cookie = Cookie::build(JWT_COOKIE_NAME, token.to_owned())
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(is_production)
        .max_age(lifetime)
        .finish();

    let csrf_cookie = Cookie::build(CSRF_COOKIE_NAME, Uuid::new_v4().to_string())
        .path("/")
        .http_only(false)
        .same_site(SameSite::Lax)
        .secure(is_production)
        .max_age(lifetime)
        .finish();

    [jwt_cookie, csrf_cookie]
}

/// Clear only the browser session cookies, preserving their original path and security attributes.
///
/// This is used for rejected, cookie-only GraphQL requests. Clearing cookies does not
/// authenticate a request, revoke a JWT, or allow the rejected operation to execute.
pub fn clear_session_cookies(is_production: bool) -> [Cookie<'static>; 2] {
    let jwt_cookie = Cookie::build(JWT_COOKIE_NAME, "")
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(is_production)
        .max_age(Duration::ZERO)
        .finish();

    let csrf_cookie = Cookie::build(CSRF_COOKIE_NAME, "")
        .path("/")
        .http_only(false)
        .same_site(SameSite::Lax)
        .secure(is_production)
        .max_age(Duration::ZERO)
        .finish();

    [jwt_cookie, csrf_cookie]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_removal_preserves_security_attributes_in_production() {
        let [jwt, csrf] = clear_session_cookies(true);
        assert_eq!(jwt.name(), JWT_COOKIE_NAME);
        assert_eq!(csrf.name(), CSRF_COOKIE_NAME);
        assert_eq!(jwt.http_only(), Some(true));
        assert_eq!(csrf.http_only(), Some(false));
        for cookie in [jwt, csrf] {
            assert_eq!(cookie.value(), "");
            assert_eq!(cookie.path(), Some("/"));
            assert_eq!(cookie.same_site(), Some(SameSite::Lax));
            assert_eq!(cookie.secure(), Some(true));
            assert_eq!(cookie.max_age(), Some(Duration::ZERO));
        }
    }
}

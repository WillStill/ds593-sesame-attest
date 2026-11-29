// context.rs defines the ContextData object to determine if info can leave the app

// Sesame checks policy relative to context (policy.rs to context.rs)
// Copying the python webapp, we only REALLY care about the requester is request.session['username']
// we set this at login and logout, so ContextData holds only that

use sesame::SesameType;
use sesame::pcon::PCon;
use sesame::policy::NoPolicy;
use sesame::verified::VerifiedRegion;
use sesame_rocket::rocket::{FromPConRequest, PConRequest, PConRequestOutcome};

#[derive(SesameType, Clone)]
pub struct ContextData {
    // Blank or None when no-one logged in
    // Policy checks see this as Option<String> (see ContextDataOut in policy.rs)
    pub email: Option<PCon<String, NoPolicy>>,
}

// Builds a ContextData for every request Rocket handles
// endpoint can ask for a Context<ContextData> argument and pass it to sesame
#[rocket::async_trait]
impl<'a, 'r> FromPConRequest<'a, 'r> for ContextData {
    type PConError = String;

    async fn from_pcon_request(
        request: PConRequest<'a, 'r>,) -> PConRequestOutcome<Self, Self::PConError> {
        // Read the "email" cookie set by the login endpoint. It carries no
        // policy of its own (NoPolicy), like the user_id cookie in the
        // tutorial: it identifies the requester rather than being data the
        // app protects.
        let email = request
            .cookies()
            .get::<NoPolicy>("email")
            .and_then(|cookie| {
                let email: PCon<String, NoPolicy> = cookie.into();
                // Treat a blank cookie as "not logged in". The login endpoint
                // only stores an email it has checked. A verified region runs
                // this pure check on the value and keeps the result inside a
                // PCon.
                email.into_verified(VerifiedRegion::new(|email: String| {
                    let email = email.trim().to_owned();
                    if email.is_empty() { None } else { Some(email) }
                }))
                .fold_in()
            });

        // Not being logged in is not an error: ContextData is still built,
        // with email = None, and the policies refuse what needs a login.
        PConRequestOutcome::Success(ContextData { email })
    }
}
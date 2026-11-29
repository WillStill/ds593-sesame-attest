// policy.rs
// who is making the request and rules Sesame enforces

use rocket::http::Cookie;
use rocket::Request;

use sesame::context::UnprotectedContext;
use sesame::pcon::PCon;
use sesame::policy::{NoPolicy, Reason, SimplePolicy};
use sesame::{SesameType, SesameTypeOut};
use sesame_rocket::policy::FrontendPolicy;
use sesame_rocket::rocket::{FromPConRequest, PConRequest, PConRequestOutcome};

// Sesame checks policies against the logged-in email from the "email" cookie or None for no logged-in user
#[derive(SesameType, Clone)]
pub struct ContextData {
    pub email: Option<PCon<String, NoPolicy>>,
}

#[rocket::async_trait]
impl<'a, 'r> FromPConRequest<'a, 'r> for ContextData {
    type PConError = String;

    async fn from_pcon_request(request: PConRequest<'a, 'r>) -> PConRequestOutcome<Self, String> {
        let email = request.cookies().get::<NoPolicy>("email").map(|cookie| cookie.into());
        PConRequestOutcome::Success(ContextData { email })
    }
}

// 1 RULE: comment text may only be saved to the database by a logged-in user under their own email 
// Sesame runs this check before the INSERT
#[derive(Clone)]
pub struct AddCommentPolicy;

impl SimplePolicy for AddCommentPolicy {
    
    fn simple_name(&self) -> String { "AddCommentPolicy".to_string() }

    fn simple_check(&self, context: &UnprotectedContext, reason: Reason<'_>) -> bool {
        let Some(ctx) = context.downcast_ref::<<ContextData as SesameTypeOut>::Out>() else {
            return false;
        };
        // Only allow a database write by a logged-in user
        let (Some(me), Reason::DB(_, params)) = (&ctx.email, reason) else {
            return false;
        };
        // params are the INSERT's values, in order: (post_id, author, content)
        mysql::from_value::<String>(params[1].clone()) == *me
    }

    fn simple_join_direct(&mut self, _other: &mut Self) {}
}

// this lets Sesame attach this policy to comment text arriving in a request
impl FrontendPolicy for AddCommentPolicy {
    fn from_request(_request: &Request<'_>) -> Self {
        AddCommentPolicy
    }

    fn from_cookie<'a, 'r>(_name: &str, _cookie: &'a Cookie<'static>, _request: &'a Request<'r>) -> Self {
        AddCommentPolicy
    }
}

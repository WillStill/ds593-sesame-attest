// policy.rs
// who is making the request and rules Sesame enforces

use rocket::http::Cookie;
use rocket::Request;

use sesame::context::UnprotectedContext;
use sesame::pcon::PCon;
use sesame::policy::{NoPolicy, Reason, SimplePolicy};
use sesame::{SesameType, SesameTypeOut};
use sesame_mysql::{schema_policy, SchemaPolicy};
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

// 2 RULE: comments may only be sent out (in a response) to a logged-in user
// Sesame attaches this policy to the author and content columns of every comment read from the database,
// then runs the check before the comments leave in the response
#[schema_policy(table = "comments", column = 2)] // author
#[schema_policy(table = "comments", column = 3)] // content
#[derive(Clone)]
pub struct ViewCommentPolicy {}

impl SimplePolicy for ViewCommentPolicy {
    // name in logs
    fn simple_name(&self) -> String {
        "ViewCommentPolicy".to_owned()
    }

    fn simple_check(&self, context: &UnprotectedContext, _reason: Reason<'_>) -> bool {
        let Some(ctx) = context.downcast_ref::<<ContextData as SesameTypeOut>::Out>() else {
            return false;
        };
        // Only allow a logged-in user to see comments
        ctx.email.is_some()
    }

    // How to merge two policies together, e.g. when a comment is joined with a post
    fn simple_join_direct(&mut self, _other: &mut Self) {}

}

impl SchemaPolicy for ViewCommentPolicy {
    // builds the policy for a row read from the database 
    // Nothing in the row changes the rule, so every comment gets the same empty policy.
    fn from_row(_table: &str, _row: &Vec<mysql::Value>) -> Self {
        ViewCommentPolicy {}
    }   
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

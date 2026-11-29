// policy.rs decides when comments can go outside the app

use rocket::Request;
use rocket::http::Cookie;
use sesame::SesameTypeOut;
use sesame::policy::{Reason, SimplePolicy};
use sesame_mysql::{schema_policy, SchemaPolicy};
use sesame_rocket::policy::FrontendPolicy;
use sesame::context::UnprotectedContext;
use crate::context::ContextData;

type ContextDataOut = <ContextData as SesameTypeOut>::Out;

// Rules the app lives by:
// everyone can see any comments (this can be changed to be more restrictive later)
// only logged in users can write comments

// everyone can see comments
#[schema_policy(table = "comments", column = 2)] // author
#[schema_policy(table = "comments", column = 3)] // content
#[derive(Clone)]
pub struct ViewCommentPolicy {}

impl SimplePolicy for ViewCommentPolicy {
    // name in logs
    fn simple_name(&self) -> String {
        "ViewCommentPolicy".to_owned()
    }

    fn simple_check(&self, _context: &UnprotectedContext, _reason: Reason<'_>) -> bool {
        // change this if we want to restrict who can see comments
        true // return true bc everyone can see comments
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

// only logged in users can write comments
#[derive(Clone)]
pub struct AddCommentPolicy {}

impl SimplePolicy for AddCommentPolicy {
    // name in logs
    fn simple_name(&self) -> String {
        "AddCommentPolicy".to_owned()
    }


    fn simple_check(&self, context: &UnprotectedContext, reason: Reason<'_>) -> bool {
        // who is making the request? no ContextData or not logged in = refuse
        let Some(ctx) = context.downcast_ref::<ContextDataOut>() else { return false };
        let Some(me) = &ctx.email else { return false };

        match reason {
            // database.rs must use exactly this statement and parameter order
            //   INSERT INTO comments (post_id, author, content) VALUES (?, ?, ?)
            Reason::DB(query, params)
                if query.starts_with("INSERT INTO comments (post_id, author, content)") =>
            {
                let author: String = mysql::from_value(params[1].clone());
                // The comment must be written under the requester's own name.
                author == *me
            }
            // any other use of submitted comment text is refused
            _ => false,
        }
    }
    
    // merge two policies together
    fn simple_join_direct(&mut self, _other: &mut Self) {}
}

impl FrontendPolicy for AddCommentPolicy {
    // Policy for a value taken from the request, such as a form field
    fn from_request<'a, 'r>(_request: &'a Request<'r>) -> Self {
        AddCommentPolicy {}
    }

    // Policy for a value taken from a cookie.
    fn from_cookie<'a, 'r>(
        _name: &str,
        _cookie: &'a Cookie<'static>,
        _request: &'a Request<'r>,
    ) -> Self {
        AddCommentPolicy {}
    }
}
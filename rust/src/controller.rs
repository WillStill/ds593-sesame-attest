// controller.rs
// two endpoints
// POST /login     {"email": "email@email.com"}, log in with email cookie that context.rs reads
// POST /comment   {"post_id": 1, "content": "lalalalala"}, saves content as logged-in user, returns post with comments

use std::sync::Arc;

use rocket::State;
use rocket::http::{SameSite, Status};
use sesame::context::Context;
use sesame::pcon::PCon;
use sesame::policy::NoPolicy;
use sesame::verified::VerifiedRegion;
use sesame_rocket::rocket::{
    post, FromPConRequest, JsonResponse, PConCookie, PConCookieJar, PConJson, PConRequest,
    PConRequestOutcome, RequestPConJson, ResponsePConJson,
};
use std::collections::HashMap;

use crate::context::ContextData;
use crate::database::Database;
use crate::model::{Comment, Post};
use crate::policy::AddCommentPolicy;


//endpoint takes LoggedIn arg runs only for logged-in user
// give 401 before endpoint starts

pub struct LoggedIn {
    pub email: PCon<String, NoPolicy>,
}

#[rocket::async_trait]
impl<'a, 'r> FromPConRequest<'a, 'r> for LoggedIn {
    type PConError = String;

    async fn from_pcon_request(request: PConRequest<'a, 'r>,) -> 
        PConRequestOutcome<Self, Self::PConError> {
        let data: ContextData = request.guard().await.unwrap();
        match data.email {
            Some(email) => PConRequestOutcome::Success(LoggedIn { email }),
            None => PConRequestOutcome::Failure((Status::Unauthorized, "not logged in".to_owned())),
        }
    }
}

// POST /login
#[derive(RequestPConJson)]
pub struct LoginRequest {
    email: PCon<String, NoPolicy>
}

#[derive(ResponsePConJson)]
pub struct LoginResponse {
    email: PCon<String, NoPolicy>,
}


// turns email all lowercase and makes sure email matches generic pattern
// returns nothing if it doesnt work, returns normal email if it does
fn normalize_email(email: String) -> Option<String> {
    let email = email.trim().to_lowercase();
    let mut parts = email.split('@');
    let (local, domain) = (parts.next()?, parts.next()?);
    if parts.next().is_some() || local.is_empty() || domain.is_empty() || email.len() > 254 {
        return None;
    }
    Some(email)
}

#[post("/login", data = "<request>")]
pub fn login(
    request: PConJson<LoginRequest>,
    cookies: PConCookieJar<'_, '_>,
    context: Context<ContextData>,
) -> Result<JsonResponse<LoginResponse, ContextData>, String> {
    //this is verified section, check email inside it so it doesnt leave PCon
    let email = request
        .into_inner()
        .email
        .into_verified(VerifiedRegion::new(normalize_email))
        .fold_in()
        .ok_or_else(|| "invalid email".to_owned())?;

    // store it in a cookie for context.rs to read later for requests
    // email has no policy so we unwrap with .discard_box()
    let cookie = PConCookie::build("email", email.clone())
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .finish();
    cookies
        .add(cookie, context.clone())
        .map_err(|_| "could not set the login cookie".to_owned())?;

    Ok(JsonResponse::from((LoginResponse { email }, context)))
}

// POST /comment

#[derive(RequestPConJson)]
pub struct CommentRequest {
    post_id: PCon<i32, NoPolicy>,
    // AddCommentPolicy: checked when the comment is written to the database
    content: PCon<String, AddCommentPolicy>,
}

#[derive(ResponsePConJson)]
pub struct CommentResponse {
    post: Post,
    comments: Vec<Comment>,
}


#[post("/comment", data = "<request>")]
pub fn add_comment(
    db: &State<Arc<Database>>,
    me: LoggedIn,
    request: PConJson<CommentRequest>,
    context: Context<ContextData>,
) -> Result<JsonResponse<CommentResponse, ContextData>, String> {
    let request = request.into_inner();

    let post = db
        .get_post(request.post_id.clone(), context.clone())?
        .ok_or_else(|| "no such post".to_owned())?;

    // The author is always the logged-in email, never something the client
    // sends. Sesame runs AddCommentPolicy before the insert; if it refuses,
    // the comment is not saved and this returns the error.
    db.add_comment(request.post_id.clone(), me.email, request.content, context.clone())?;

    // Return the post with every comment. Each comment's author and content
    // carry ViewCommentPolicy, which Sesame checks before they leave in the
    // response.
    let comments = db.get_comments(request.post_id, context.clone())?;
    Ok(JsonResponse::from((CommentResponse { post, comments }, context)))
}
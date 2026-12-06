// main.rs: comment app with Sesame
//
// POST /login    {"email": "alice@example.com"}   sets the "email" cookie
// POST /logout   {}                               removes the "email" cookie
// POST /comment  {"post_id": 1, "content": "hi"}  saves a comment as the logged-in user and returns all comments on that post
// POST /comments {"post_id": 1}                   returns all comments on that post (logged-in users only)

mod policy;

use std::collections::HashMap; // used by ResponsePConJson, error otherwise
use std::sync::Mutex;

use rocket::fs::FileServer;
use rocket::State;

use sesame::context::Context;
use sesame::pcon::PCon;
use sesame::policy::NoPolicy;
use sesame_mysql::{from_value, PConOpts, SesameConn};
use sesame_rocket::rocket::{
    post, routes, JsonResponse, PConCookie, PConCookieJar, PConJson, RequestPConJson,
    ResponsePConJson, SesameRocket, SesameRoute,
};

use policy::{AddCommentPolicy, ContextData, ViewCommentPolicy};

// the request and response bodies, every value is a data plus policy wrapped in PCon
#[derive(RequestPConJson)]
pub struct Login {
    email: PCon<String, NoPolicy>,
}

#[derive(RequestPConJson)]
pub struct NewComment {
    post_id: PCon<i32, NoPolicy>,
    content: PCon<String, AddCommentPolicy>,
}

#[derive(RequestPConJson)]
pub struct ViewComments {
    post_id: PCon<i32, NoPolicy>,
}

// author and content carry ViewCommentPolicy, attached when the row is read from the database
#[derive(ResponsePConJson)]
pub struct Comment {
    author: PCon<String, ViewCommentPolicy>,
    content: PCon<String, ViewCommentPolicy>,
}

#[post("/login", data = "<body>")]
fn login(
    body: PConJson<Login>,
    cookies: PConCookieJar<'_, '_>,
    context: Context<ContextData>,  ) ->

    Result<JsonResponse<PCon<String, NoPolicy>, ContextData>, String> {
    // email has no policy, so it can be unwrapped and checked as a String
    // simple app, but should probably have policy so email cant be stolen
    let email = body.into_inner().email.discard_box().trim().to_lowercase();
    if !email.contains('@') {
        return Err("invalid email".to_string());
    }
    let email = PCon::new(email, NoPolicy {});

    // setting a cookie is a Sesame sink where the value's policy is checked first
    let cookie = PConCookie::build("email", email.clone()).http_only(true).finish();
    cookies.add(cookie, context.clone()).map_err(|_| "could not set cookie")?;
    Ok(JsonResponse::from((email, context)))
}

#[post("/logout")]
fn logout(
    cookies: PConCookieJar<'_, '_>,
    context: Context<ContextData>,  ) ->

    Result<JsonResponse<PCon<String, NoPolicy>, ContextData>, String> {
    // removing the cookie means later requests have no logged-in user (ContextData.email is None)
    if let Some(cookie) = cookies.get::<NoPolicy>("email") {
        cookies.remove(cookie);
    }
    Ok(JsonResponse::from((PCon::new("logged out".to_string(), NoPolicy {}), context)))
}


#[post("/comment", data = "<body>")]
fn comment(
    db: &State<Mutex<SesameConn>>,
    me: ContextData,
    body: PConJson<NewComment>,
    context: Context<ContextData>,  ) -> 
    
    Result<JsonResponse<Vec<Comment>, ContextData>, String> {
    // no login check here: if no one is logged in, the author is blank and
    // Sesame's AddCommentPolicy refuses the INSERT (it needs a logged-in user)
    let author = me.email.unwrap_or(PCon::new(String::new(), NoPolicy {}));
    let body = body.into_inner();
    let mut conn = db.lock().unwrap();

    // Sesame runs AddCommentPolicy on `content` before this INSERT happens.
    conn.exec_drop(
        "INSERT INTO comments (post_id, author, content) VALUES (?, ?, ?)",
        (body.post_id.clone(), author, body.content),
        context.clone(),
    )
    .map_err(|e| e.to_string())?;

    let comments = load_comments(&mut conn, body.post_id, context.clone())?;
    // Sesame runs ViewCommentPolicy on each comment before the response is sent
    Ok(JsonResponse::from((comments, context)))
}

#[post("/comments", data = "<body>")]
fn view_comments(
    db: &State<Mutex<SesameConn>>,
    body: PConJson<ViewComments>,
    context: Context<ContextData>,  ) ->

    Result<JsonResponse<Vec<Comment>, ContextData>, String> {
    // no login check here: Sesame runs ViewCommentPolicy before the comments
    // leave in the response, and refuses if no one is logged in
    let mut conn = db.lock().unwrap();
    let comments = load_comments(&mut conn, body.into_inner().post_id, context.clone())?;
    Ok(JsonResponse::from((comments, context)))
}

// every comment on a post, oldest first
// columns are read by position and must match the column numbers in ViewCommentPolicy:
// (id, post_id, author, content), so author = 2 and content = 3
fn load_comments(
    conn: &mut SesameConn,
    post_id: PCon<i32, NoPolicy>,
    context: Context<ContextData>,  ) ->

    Result<Vec<Comment>, String> {
    let rows = conn.exec_iter(
            "SELECT id, post_id, author, content FROM comments WHERE post_id = ? ORDER BY id",
            (post_id,),
            context,
        )
        .map_err(|e| e.to_string())?;

    let mut comments = Vec::new();

    for row in rows {
        let row = row.map_err(|e| e.to_string())?;

        comments.push(Comment {
            author: from_value(row.get(2).unwrap())?,
            content: from_value(row.get(3).unwrap())?,
        });
    }

    Ok(comments)
}

#[rocket::main]
async fn main() {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or("mysql://root:password@127.0.0.1:3306/poster".to_string());
    let mut conn = SesameConn::new(PConOpts::from_url(&url).unwrap()).expect("can't reach MySQL");

    // Server setup with no user data, no policy checks needed
    conn.query_drop(
        "CREATE TABLE IF NOT EXISTS posts (id INT PRIMARY KEY, title VARCHAR(100), content TEXT)",
    ).unwrap();

    conn.query_drop(
        "CREATE TABLE IF NOT EXISTS comments (id INT PRIMARY KEY AUTO_INCREMENT,
         post_id INT NOT NULL, author VARCHAR(254) NOT NULL, content TEXT NOT NULL,
         FOREIGN KEY (post_id) REFERENCES posts(id))",
    ).unwrap();
    
    conn.query_drop(
        "INSERT IGNORE INTO posts VALUES (1, 'Sample Post TITLE', 'This is text, lovely text body, lalalalala')",
    ).unwrap();

    SesameRocket::build()
        .manage(Mutex::new(conn))
        .mount("/", routes![login, logout, comment, view_comments])
        // the page in static
        .mount("/", vec![SesameRoute::from(FileServer::from("static"))])
        .launch()
        .await
        .unwrap();
}

# Rust Poster App

## Setup
### Windows Local Run Requirements (No attestation yet)
* Git
* MySQL (install via the two methods:)
    * Docker Desktop 
    * MySQL Community Server
* Rust (from rustup installation)
    * Visual Studio Build Tools (install from rustup)

**MUST HAVE IN REPO**  
`Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `src\`, `static\`

Sesame is pulled from GitHub rather than being downloaded 

### Setup Instructions

1. Install everything above
2. Clone `ds593-sesame-attest` repo
3. Start MySQL
4. cd into `rust-simplified` folder, and run `cargo run`
5. open the localhost at http://127.0.0.1:8000

## Endpoints
4 endpoints:
* POST /login
* POST /logout
* POST /comment
* POST /comments

### POST /login
`{"email": "alice@example.com"}`  
Checks the email contains an `@`, lower-cases it, and stores it in the `email` cookie (no password). Returns the email as a JSON string, e.g. `"alice@example.com"`. Setting the cookie is a Sesame sink, so its policy is checked before the cookie is written.

### POST /logout
No body needed.  
Removes the `email` cookie, so later requests have no logged-in user and Sesame refuses `/comment` and `/comments`. Returns `"logged out"`.

### POST /comment
`{"post_id": 1, "content": "Nice post!"}`  
Saves the comment with the logged-in email as the author, then returns every comment on that post as a list of `{"author", "content"}`. Before the INSERT, Sesame runs `AddCommentPolicy`, which only allows the write if the author is the logged-in user. The endpoint itself does not check for a login: if no one is logged in, Sesame refuses the write. The returned comments are checked by `ViewCommentPolicy`, like `/comments`.

### POST /comments
`{"post_id": 1}`  
Returns every comment on that post as a list of `{"author", "content"}`, without adding one. Comments read from the database carry `ViewCommentPolicy` on their `author` and `content` columns. Before the response is sent, Sesame runs it, and it only allows the comments out to a logged-in user. A request with no `email` cookie gets an error instead of the comments.

## Code layout
* `src/main.rs`: the four endpoints and start-up (database tables, routes, the page)
* `src/policy.rs`: `ContextData` (who is logged in), `AddCommentPolicy` (only logged-in users write comments, under their own email) and `ViewCommentPolicy` (only logged-in users see comments): the rules Sesame enforces
* `static/index.html`: the test page served at `/`

Run `cargo run` from the `rust-simplified` folder: the page is served from the relative path `static`.

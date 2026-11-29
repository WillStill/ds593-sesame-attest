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
4. cd into `rust` folder, and run `cargo run`
5. open the localhost at http://127.0.0.1:8000

## Endpoints
2 endpoints:
* POST /login
* POST /comment

### POST /login
`{"email": "alice@example.com"}`  
Checks the email contains an `@`, lower-cases it, and stores it in the `email` cookie (no password). Returns the email as a JSON string, e.g. `"alice@example.com"`. Setting the cookie is a Sesame sink, so its policy is checked before the cookie is written.

### POST /comment
`{"post_id": 1, "content": "Nice post!"}`  
Saves the comment with the logged-in email as the author, then returns every comment on that post as a list of `{"author", "content"}`. Before the INSERT, Sesame runs `AddCommentPolicy`, which only allows the write if the author is the logged-in user.

## Code layout
* `src/main.rs`: the two endpoints and start-up (database tables, routes, the page)
* `src/policy.rs`: `ContextData` (who is logged in) and `AddCommentPolicy` (the rule Sesame enforces)
* `static/index.html`: the test page served at `/`

Run `cargo run` from the `rust` folder: the page is served from the relative path `static`.

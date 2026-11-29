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
`Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `src\`, `static\`, `vendor\funty-1.2.0\`

Sesame is pulled from GitHub rather than being downloaded to the `vendor` folder.  
`funty-1.2.0` is needed in the vendor folder because the creators withdrew it after Sesame was created, and Sesame still uses that version.


### Setup Instructions

1. Install everything above
2. Clone `ds593-sesame-attest` repo
3. Start MySQL
4. cd into `rust` folder, and run `cargo run`
5. open the localhost at http://127.0.0.1:8000

## Endpoints
2 endpoints:
* POST /login
* POSt /comment

### POST /login
`{"email": "alice@example.com"}`  
Checks the email is shaped like one, lower-case, and stores it as `email` cookie without a password. Sesame ensures it stays in a PCon, and the policy is checked before the cookie is written.

### POST /comment
`{"post_id": 1, "content": "Sample Post"}`  
Saves the comment with the logged-in email as the author and returns the post with all it's comments. Sesame enforces that `AddCommentPolicy` checks that the author is logged-in as a user, and `ViewCommentPolicy` is checked before a response is sent.


# Changes: Sesame blocks logged-out users from reading and writing comments

## Summary
Before these changes, anyone could read comments. The only thing that stopped a logged-out user from commenting was an ordinary `if` in the `/comment` handler, not Sesame.

Now Sesame policies are what refuse both actions:

| Action | Who stops a logged-out user | When |
|---|---|---|
| Write a comment (`POST /comment`) | `AddCommentPolicy` | before the `INSERT` runs |
| Read comments (`POST /comment`, `POST /comments`) | `ViewCommentPolicy` (new) | as `load_comments` reads them, before the response is built |

Both refusals reach the page the same way: Sesame returns a `PolicyCheckFailed` error, the handler returns it as `Err(String)`, and the page shows the text.

New endpoints: `POST /comments` (view comments) and `POST /logout`. The page logs you out on every load and on every exit.

Files changed: `src/policy.rs`, `src/main.rs`, `static/index.html`, `README.md`.

---

## Background: how Sesame decides
Three pieces work together:

1. **Data is wrapped**: every protected value is a `PCon<T, Policy>`, the value plus the rule for where it may go. Handler code can't read the value out without going through Sesame.
2. **The context says who is asking**: `ContextData` (`src/policy.rs`) is built for every request from the `email` cookie. `email` is `Some(...)` when logged in and `None` when not. Handlers pass it to Sesame as `Context<ContextData>`.
3. **Sinks check the policy**: when wrapped data tries to leave the app (a database write, a cookie, an HTTP response), Sesame calls the policy's `simple_check(context, reason)`. If it returns `false`, the data does not leave and an error comes back instead.

So a rule is written once, on the data, and it holds in every endpoint that touches that data. A handler can't forget it.

---

## 1. `ViewCommentPolicy` (new) in `src/policy.rs`
**What it does:** only lets comment text leave the app for a logged-in user.

```rust
#[schema_policy(table = "comments", column = 2)] // author
#[schema_policy(table = "comments", column = 3)] // content
#[derive(Clone)]
pub struct ViewCommentPolicy {}
```

**How it works:**
- `#[schema_policy(...)]` registers the policy with `sesame_mysql` for columns 2 (`author`) and 3 (`content`) of the `comments` table. Column numbers count from 0 in the table's order: `id, post_id, author, content`.
- When a query reads those columns, `SchemaPolicy::from_row` builds the policy for that row, and Sesame wraps each value in it. Every row gets the same empty `ViewCommentPolicy {}`, because the rule doesn't depend on what's in the row.
- `simple_check` gets the request's context and allows the data out only if someone is logged in:
  ```rust
  let Some(ctx) = context.downcast_ref::<<ContextData as SesameTypeOut>::Out>() else {
      return false;
  };
  ctx.email.is_some()
  ```
  If the context isn't a `ContextData`, it also refuses, so an unknown context fails closed.
- `simple_join_direct` is empty. It's only used when Sesame combines two of these policies, and two identical policies need nothing merged.

The pattern is copied from `rust/src/policy.rs`. There `simple_check` returns `true` (everyone can read), and here it's changed to require a login.

---

## 2. `Comment` now carries `ViewCommentPolicy` in `src/main.rs`
```rust
#[derive(ResponsePConJson)]
pub struct Comment {
    author: PCon<String, ViewCommentPolicy>,
    content: PCon<String, ViewCommentPolicy>,
}
```
**Why it matters:** this is what connects the policy to the response. `from_value(row.get(i))` turns a database value into a `PCon` with the policy from step 1 attached. `ResponsePConJson` lets `JsonResponse` serialize the struct, and it checks each field's policy as part of sending. Before this change the fields were `NoPolicy`, so nothing was checked.

---

## 3. `load_comments` helper (new) in `src/main.rs`
**What it does:** reads every comment on a post, oldest first. It's shared by `/comment` and `/comments`.

```rust
"SELECT id, post_id, author, content FROM comments WHERE post_id = ? ORDER BY id"
...
author:  from_value(row.get(2).unwrap())?,
content: from_value(row.get(3).unwrap())?,
```
**Why the query changed:** it used to be `SELECT author, content`. With the policy registered for columns 2 and 3, the query now selects all columns in table order, so `author` and `content` sit at positions 2 and 3. This is the same as the working `rust/` app (`rust/src/database.rs`, `get_comments`). Keep the column order in sync with the `schema_policy` numbers if you change either.

**The policy check:** for each comment it asks Sesame to run `ViewCommentPolicy` on `author` and `content`:
```rust
let check = ExtensionContext::new(context.clone());
...
comment.author.checked_extension_ref(&mut ViewCheck, &check, Reason::Response)
    .map_err(|e| e.to_string())?;
comment.content.checked_extension_ref(&mut ViewCheck, &check, Reason::Response)
    .map_err(|e| e.to_string())?;
```
- `checked_extension_ref` is the same Sesame function the database and JSON sinks use to check a policy. If the check fails it returns `SesameError::PolicyCheckFailed`, and `map_err(|e| e.to_string())?` returns that as the handler's `Err(String)`. This mirrors how the `INSERT` in `/comment` returns `AddCommentPolicy`'s refusal.
- `ViewCheck` is a small extension that does nothing with the data (`apply_ref` returns `()`). It exists only so Sesame can run the check, and it never reveals the comment. Sesame's source says custom extensions should be written or reviewed by the Sesame team.
- If the post has no comments, there is nothing to check, so a logged-out user gets an empty list. No data is revealed.

---

## 4. `POST /comments` (new endpoint) in `src/main.rs`
**Request:** `{"post_id": 1}`. **Response:** `[{"author": "...", "content": "..."}, ...]`

```rust
#[post("/comments", data = "<body>")]
fn view_comments(db, body: PConJson<ViewComments>, context: Context<ContextData>) -> ... {
    let mut conn = db.lock().unwrap();
    let comments = load_comments(&mut conn, body.into_inner().post_id, context.clone())?;
    Ok(JsonResponse::from((comments, context)))
}
```
**How it works:** the handler has **no login check**. `load_comments` asks Sesame to run `ViewCommentPolicy::simple_check` on every `author` and `content` (section 3):
- Logged in: the check passes, and the comments go to `JsonResponse`, which checks them again as it sends them.
- Not logged in: the check fails, and the handler returns `PolicyCheckFailed("Policy check failed ViewCommentPolicy")` as text instead of the comments.

`ViewComments` is the request body struct. `post_id` is `NoPolicy` because a post id isn't private.

---

## 5. `POST /comment`: Sesame now does the login check
**Before:**
```rust
let author = me.email.ok_or("log in first")?;   // plain Rust check, Sesame never ran
```
**After:**
```rust
let author = me.email.unwrap_or(PCon::new(String::new(), NoPolicy {}));
```
**How it works now:**
- With no cookie, the author is a blank string and the handler continues to `conn.exec_drop("INSERT INTO comments ...", ..., context)`.
- The comment text in the request is wrapped in `AddCommentPolicy` (`NewComment.content`). The database write is a sink, so Sesame first calls `AddCommentPolicy::simple_check` with `Reason::DB(query, params)`. That policy (unchanged) refuses when `ctx.email` is `None`, and it only allows the write when the `author` parameter equals the logged-in email.
- Testing with no cookie returned `SesameError(PolicyCheckFailed("Policy check failed AnyPolicy(AddCommentPolicy)"))`, and no row was inserted.
- After a successful insert, the handler returns all comments through `load_comments`, so `ViewCommentPolicy` is also checked on them.

---

## 6. `POST /logout` (new endpoint) in `src/main.rs`
```rust
#[post("/logout")]
fn logout(cookies: PConCookieJar<'_, '_>, context: Context<ContextData>) -> ... {
    if let Some(cookie) = cookies.get::<NoPolicy>("email") {
        cookies.remove(cookie);
    }
    Ok(JsonResponse::from((PCon::new("logged out".to_string(), NoPolicy {}), context)))
}
```
**How it works:** it deletes the `email` cookie through Sesame's `PConCookieJar`. On the next request, `ContextData::from_pcon_request` finds no cookie, sets `email: None`, and both policies above refuse. It takes no body and returns `"logged out"` as JSON.

All four routes are mounted in `main()` with `routes![login, logout, comment, view_comments]`.

---

## 7. Test page: `static/index.html`
- **Show comments button:** calls `POST /comments` and lists the result. The list-drawing code moved into `showComments()` so both buttons use it.
- **Log out button:** calls `POST /logout` and resets the "Not logged in." text.
- **Logged out on load:** `send("/logout", {})` runs every time the page loads, so a refresh or a later visit always starts logged out.
- **Logged out on exit:** `window.addEventListener("pagehide", () => navigator.sendBeacon("/logout"))`. `sendBeacon` is made for requests sent while a page is closing. It covers closing the tab, refreshing, and navigating away. The logout on load is the backup when the browser doesn't run it, for example after a crash.
- **Error handling in `send()`:** a Sesame refusal comes back as text, which the page shows. A non-OK HTTP status (for example a server error) also shows a message instead of failing silently.
- **Log out clears the list:** logging out replaces the comment list with "Log in and press Show comments to see them.", so comments loaded while logged in don't stay on screen.

Why this was needed: "Not logged in." is just the page's starting text. Before, a reload showed it even though the browser still had the `email` cookie, so the server treated you as logged in. That's why an early test seemed to let a logged-out user comment.

---

## 8. `README.md`
- Setup step 4 and the last line now say to run from `rust-simplified`. They used to say `rust`, which is the other app.
- Endpoint list is now 4, with new sections for `POST /logout` and `POST /comments`. The `POST /comment` text explains that Sesame does the refusing.
- The code layout lists `ViewCommentPolicy`.

---

## How a request flows now
```
browser ──cookie──▶ ContextData { email: Some / None }      (policy.rs, every request)
                            │
POST /comment  ── INSERT ──▶ AddCommentPolicy.simple_check   ✗ no login → PolicyCheckFailed, nothing saved
                            │
          load_comments ──▶ rows wrapped in ViewCommentPolicy (schema_policy, columns 2 and 3)
                            │
POST /comments ─ load_comments ─▶ ViewCommentPolicy.simple_check ✗ no login → PolicyCheckFailed, no comments sent
                            │
                  JsonResponse ──▶ checks ViewCommentPolicy again as it sends
```

## Known limitations
- **No password.** `/login` accepts any email, so "logged in" means "claims an email".
- **Refusals return HTTP 200** with the error text, for both `/comment` and `/comments`. Rocket sends an `Err(String)` with status 200, so the data is blocked but the status code is misleading.
- **Auto-logout is enforced by the page.** A client calling the API directly (curl, PowerShell) keeps its cookie until it calls `/logout` or the browser session ends. A short cookie lifetime set in `login` would enforce this on the server.

## How to test
1. Start MySQL. In `rust-simplified`, run `cargo run`, then open http://127.0.0.1:8000.
2. Without logging in, "Add comment" and "Show comments" are both refused.
3. Log in: both work.
4. Refresh, or close and reopen the tab: both are refused again.
5. With no cookie, from PowerShell:
   ```powershell
   Invoke-WebRequest -UseBasicParsing -Method Post -Uri http://127.0.0.1:8000/comments -ContentType application/json -Body '{"post_id":1}'
   ```
   It should return `PolicyCheckFailed("Policy check failed ViewCommentPolicy")` instead of the comments (as long as the post has at least one comment).

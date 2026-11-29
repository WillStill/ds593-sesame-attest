// database.rs: all database access for the poster app.
use std::sync::Mutex;

use mysql::prelude::*;
use mysql::{Conn, Opts};
use sesame::context::Context;
use sesame::pcon::PCon;
use sesame::policy::NoPolicy;
use sesame_mysql::{PConOpts, SesameConn};

use crate::context::ContextData;
use crate::model::{Comment, Post};
use crate::policy::AddCommentPolicy;


// sesame_mysql, wraps the mysql crate. we using MySQL now
//
// Two connections:
//   setup_conn  plain mysql connection, used only at start-up to create the
//               tables and seed the sample post. That is server-owned data,
//               not user data, so it needs no policy checks.
//   conn        Sesame connection used for everything at request time. Rows
//               it reads come back as PCons, and every write it makes runs
//               the policy checks of the values being written.

pub struct Database {
    conn: Mutex<SesameConn>,
}

impl Database {
    // Connect, create the tables if needed, and seed the sample post.
    // url looks like "mysql://user:password@127.0.0.1:3306/poster".
    pub fn new(url: &str) -> Result<Self, String> {
        let mut setup_conn =
            Conn::new(Opts::from_url(url).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;

        // Column order matters: model.rs reads columns by position, and
        // policy.rs registers ViewCommentPolicy on comments columns 2 and 3.
        // Lengths match the Django models (title 100, author 50).
        setup_conn
            .query_drop(
                "CREATE TABLE IF NOT EXISTS posts (
                     id INT PRIMARY KEY,
                     title VARCHAR(100) NOT NULL,
                     content TEXT NOT NULL
                 )",
            )
            .map_err(|e| e.to_string())?;
        setup_conn
            .query_drop(
                "CREATE TABLE IF NOT EXISTS comments (
                     id INT PRIMARY KEY AUTO_INCREMENT,
                     post_id INT NOT NULL,
                     author VARCHAR(254) NOT NULL,
                     content TEXT NOT NULL,
                     FOREIGN KEY (post_id) REFERENCES posts(id) ON DELETE CASCADE
                 )",
            )
            .map_err(|e| e.to_string())?;

        // Same sample post as the Python app's get_or_create(id=1, ...).
        setup_conn
            .exec_drop(
                "INSERT IGNORE INTO posts (id, title, content) VALUES (?, ?, ?)",
                (1, "Sample Post TITLE", "This is text, lovely text body, lalalalala"),
            )
            .map_err(|e| e.to_string())?;

        // GUESSED: the tutorial does not show how a SesameConn is opened.
        // This mirrors the mysql crate's Conn::new(Opts::from_url(url)).
        let conn = SesameConn::new(PConOpts::from_url(url).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;

        Ok(Database { conn: Mutex::new(conn) })
    }

    // Python: Post.objects.get(id=post_id)
    pub fn get_post(
        &self,
        id: PCon<i32, NoPolicy>,
        context: Context<ContextData>,
    ) -> Result<Option<Post>, String> {
        let mut conn = self.conn.lock().unwrap();
        // GUESSED: the tutorial does not show a read. exec_iter mirrors the
        // mysql crate; each row comes back as a PConRow (see model.rs).
        let rows = conn
            .exec_iter("SELECT id, title, content FROM posts WHERE id = ?", (id,), context)
            .map_err(|e| e.to_string())?;
                // Each row is a Result: reading it can fail, so check it before converting.
                // Each row is a Result: reading it can fail, so check it before converting.
        // Stored in a variable first, so everything borrowing conn is finished
        // before conn is dropped at the end of the function.
        let post = match rows.into_iter().next() {
            None => None,
            Some(row) => Some(Post::from(row.map_err(|e| e.to_string())?)),
        };
        Ok(post)
    }

    // Python: post.comments.all()
    // Selects every column in table order, matching model.rs's From<PConRow>.
    pub fn get_comments(
        &self,
        post_id: PCon<i32, NoPolicy>,
        context: Context<ContextData>,
    ) -> Result<Vec<Comment>, String> {
        let mut conn = self.conn.lock().unwrap();
        let rows = conn
            .exec_iter(
                "SELECT id, post_id, author, content FROM comments WHERE post_id = ? ORDER BY id",
                (post_id,),
                context,
            )
            .map_err(|e| e.to_string())?;
                // Each row is a Result; collecting into Result<Vec<_>, _> stops at the
        // first row that failed and returns its error.
        let comments = rows
            .into_iter()
            .map(|row| row.map(Comment::from).map_err(|e| e.to_string()))
            .collect::<Result<Vec<Comment>, String>>();
        comments
    }

    // Python: Comment.objects.create(post=post, author=username, content=content)
    //
    // content carries AddCommentPolicy, so Sesame runs that policy's check
    // before the insert: the requester must be logged in and author must be
    // their username. If the check fails, the insert does not happen and an
    // error comes back.
    pub fn add_comment(
        &self,
        post_id: PCon<i32, NoPolicy>,
        author: PCon<String, NoPolicy>,
        content: PCon<String, AddCommentPolicy>,
        context: Context<ContextData>,
    ) -> Result<(), String> {
        let mut conn = self.conn.lock().unwrap();
        // AddCommentPolicy matches on this exact statement and parameter order.
        conn.exec_drop(
            "INSERT INTO comments (post_id, author, content) VALUES (?, ?, ?)",
            (post_id, author, content),
            context,
        )
        .map_err(|e| e.to_string())
    }
}
// model.rs

// all dependencies are in Cargo.toml rather than downloaded to the .venv
// Cargo.toml points at where they are located

use sesame::SesameType;
use sesame::pcon::PCon;
use sesame::policy::NoPolicy;
use sesame_mysql::{from_value, PConRow};
use sesame_rocket::rocket::ResponsePConJson;
use crate::policy::ViewCommentPolicy;
use std::collections::HashMap;

// Copying these structs from the python webapp
// Post(title, content)
// Comment(post -> Post, author, content)

#[derive(SesameType, ResponsePConJson, Clone)]
pub struct Post {
    pub id: PCon<i32, NoPolicy>,
    pub title: PCon<String, NoPolicy>,
    pub content: PCon<String, NoPolicy>,
}

#[derive(SesameType, ResponsePConJson, Clone)]
pub struct Comment {
    pub id: PCon<i32, NoPolicy>,
    pub post_id: PCon<i32, NoPolicy>,
    pub author: PCon<String, ViewCommentPolicy>,
    pub content: PCon<String, ViewCommentPolicy>,
}

// the PCon added before the type is a Sesame container

// build a Post from a database row
// columns are read by position, so the query must select them in this order:
//   SELECT id, title, content FROM posts
impl From<PConRow> for Post {
    fn from(row: PConRow) -> Self {
        Post {
            id: from_value(row.get(0).unwrap()).unwrap(),
            title: from_value(row.get(1).unwrap()).unwrap(),
            content: from_value(row.get(2).unwrap()).unwrap(),
        }
    }
}

// build a comment from a database row
//   SELECT id, post_id, author, content FROM comments
// each value arrives already wrapped in the policy from policy.rs for its column
impl From<PConRow> for Comment {
    fn from(row: PConRow) -> Self {
        Comment {
            id: from_value(row.get(0).unwrap()).unwrap(),
            post_id: from_value(row.get(1).unwrap()).unwrap(),
            author: from_value(row.get(2).unwrap()).unwrap(),
            content: from_value(row.get(3).unwrap()).unwrap(),
        }
    }
}
// main.rs to connect database to web server

mod context;
mod controller;
mod database;
mod model;
mod policy;
 
use std::sync::Arc;

use rocket::fs::FileServer;
use sesame_rocket::rocket::{routes, SesameRocket, SesameRoute};

use crate::database::Database;

 
#[rocket::main]
async fn main() {
    // Set DATABASE_URL to override, e.g.
    //   DATABASE_URL=mysql://root:password@127.0.0.1:3306/poster cargo run
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "mysql://root:password@127.0.0.1:3306/poster".to_owned());
 
    let db = match Database::new(&url) {
        Ok(db) => db,
        Err(e) => {
            eprintln!("could not set up the database at {url}: {e}");
            std::process::exit(1);
        }
    };
 
    let result = SesameRocket::build()
        // Arc because the endpoints ask for &State<Arc<Database>>, as in the tutorial.
        .manage(Arc::new(db))
        .mount("/", routes![controller::login, controller::add_comment])
        // The browser page: serves static/index.html at "/". It contains no
        // user data (it only calls the two JSON endpoints), so it needs no policy.
        .mount("/", vec![SesameRoute::from(FileServer::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/static"
        )))])
        .launch()
        .await;
 
    if let Err(e) = result {
        eprintln!("rocket failed to launch: {e}");
    }
}
use std::{fs, process};

use diesel::{ExpressionMethods, PgConnection, RunQueryDsl, SelectableHelper, query_dsl::methods::{FilterDsl, SelectDsl}};
use dotenvy::dotenv;
use rocket::{form::{Context, Form}, get, http::{Cookie, CookieJar, uri::Absolute}, launch, post, response::Redirect, routes, uri};
use rocket_dyn_templates::{Template};
use rocket_sync_db_pools::database;

use crate::{directory::pipeline_dir, login::{LoggedInUser, Login, verify_pass}, models::User, schema::users};

pub mod directory;
pub mod login;
pub mod models;
pub mod schema;

const HOST: Absolute<'static> = uri!("http://localhost:8000");

#[database("database")]
struct Users(PgConnection);

#[launch]
fn rocket() -> _ {
    dotenv().ok();

    let pipeline_dir = pipeline_dir().unwrap_or_default();

    if let Ok(result) = fs::exists(&pipeline_dir) && !result {
        match fs::create_dir(&pipeline_dir) {
            Ok(_) => {}
            Err(_) => {
                println!("Failed to create pipeline-rs directory.");
                process::exit(0);
            }
        }
    }

    rocket::build()
        .mount("/", routes![index, home_page])
        .mount("/login", routes![login_page, accept_login])
        .attach(Template::fairing())
        .attach(Users::fairing())
}

#[get("/")]
fn index() -> Template {
    Template::render("index", Context::default())
}

#[get("/")]
fn login_page() -> Template {
    Template::render("login", Context::default())
}

#[get("/dashboard")]
fn home_page(_user: LoggedInUser) -> Template {
    Template::render("dashboard-home", Context::default())
}

#[post("/", data = "<form>")]
async fn accept_login(form: Form<Login>, cookies: &CookieJar<'_>, db: Users) -> Redirect {
    let username = form.username.clone();
    let user = db.run(move | c| users::table.select(User::as_select())
    .filter(users::username.eq(&username))
    .first(c)).await;

    if let Ok(user) = user && verify_pass(&user.saltpass, &form.password) {
        let id = user.id;
        cookies.add(Cookie::new("user_id", format!("{:?}", id)));

        Redirect::to(uri!(HOST, home_page()))
    } else {
        return Redirect::to("/login")
    }
}
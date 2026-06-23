use std::{fs::{self, File}, path::PathBuf, process};

use diesel::{ExpressionMethods, PgConnection, RunQueryDsl, SelectableHelper, insert_into, query_dsl::methods::{FilterDsl, SelectDsl}};
use dotenvy::dotenv;
use rocket::{fairing::AdHoc, form::{Context, Form}, get, http::{Cookie, CookieJar, uri::Absolute}, launch, post, response::Redirect, routes, tokio, uri};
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
        .attach(AdHoc::try_on_ignite("Create admin profile", |rocket| async {
            let users_pool = match Users::pool(&rocket) {
                Some(users_pool) => users_pool.clone(),
                None => return Err(rocket),
            };

            tokio::task::spawn(async move {
                use schema::users::dsl::*;
                if let Some(conn) = users_pool.get().await {
                    // TODO: Replace this with a more efficient check. IE: querying the db to see if ADMIN_USER exists.
                    let mut first_run_file = PathBuf::from(pipeline_dir);
                    first_run_file.push(".admin-user-exists");
                    
                    // only insert admin user if the .admin-user-exists file does not exist.
                    if let Ok(result) = fs::exists(&first_run_file) && !result {
                        let modified_rows = conn.run(|c| insert_into(users)
                            .values((id.eq(1337), username.eq(dotenvy::var("ADMIN_USER").unwrap()), saltpass.eq(bcrypt::hash(dotenvy::var("ADMIN_PASSWORD").unwrap(), bcrypt::DEFAULT_COST).unwrap())))
                            .execute(c)).await;
                        println!("Added admin profile; modified {:?} rows", modified_rows);
                        File::create(&first_run_file).unwrap();
                    }
                }
            });
            Ok(rocket)
        }))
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
        let mut cookie = Cookie::new("user_id", format!("{:?}", id));
        cookie.set_path("/");
        
        cookies.add(cookie);

        Redirect::to(uri!(HOST, home_page()))
    } else {
        return Redirect::to("/login")
    }
}
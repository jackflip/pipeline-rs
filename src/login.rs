use bcrypt::verify;
use diesel::{ExpressionMethods, RunQueryDsl, SelectableHelper, query_dsl::methods::{FilterDsl, SelectDsl}};
use rocket::{FromForm, Request, http::Status, outcome::{try_outcome}, request::{FromRequest, Outcome}};

use crate::{Users, models::User, schema};

#[derive(Debug, FromForm)]
pub struct Login {
    #[field(validate = len(1..))]
    pub username: String,
    
    #[field(validate = len(1..25))]
    pub password: String,
}

pub fn verify_pass(hashed: &str, target: &str) -> bool {
    verify(target, hashed).unwrap()
}

// Request guard for a user that has successfully logged in.
pub struct LoggedInUser {
    pub id: i32 
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for LoggedInUser {
    type Error = ();

    async fn from_request(request: &'r Request<'_>) -> Outcome<LoggedInUser, ()> {
        let db = try_outcome!(request.guard::<Users>().await);
        
        let id = request.cookies()
            .get("user_id")
            .and_then(|cookie| cookie.value().parse::<i32>().ok());
        
        match id {
            Some(id) => {
                let uid_search = db.run(move |c| schema::users::table.select(User::as_select())
                    .filter(schema::users::id.eq(&id))
                    .first(c)).await;

                if let Ok(_) = uid_search {
                    Outcome::Success(LoggedInUser { id })
                } else {
                    Outcome::Forward(Status::Unauthorized)
                }
            }
            None => {
                Outcome::Forward(Status::Unauthorized)
            }
        }
    }
}
 
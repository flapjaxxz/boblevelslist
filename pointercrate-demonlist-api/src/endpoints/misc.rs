use pointercrate_core_api::error::Result;
use pointercrate_core_macros::localized;
use pointercrate_demonlist::{config, error::DemonlistError, LIST_ADMINISTRATOR};
use pointercrate_user::auth::ApiToken;
use pointercrate_user_api::auth::Auth;
use rocket::{http::Status, serde::json::Json};
use serde::Deserialize;
use serde_json::{json, Value};

#[rocket::get("/")]
pub fn list_information() -> Json<Value> {
    let data = json! {
        {
            "list_size": config::list_size(),
            "extended_list_size": config::extended_list_size()
        }
    };

    Json(data)
}

#[derive(Deserialize)]
pub struct ListBrackets {
    list_size: i16,
    extended_list_size: i16,
}

/// Lets list administrators change where the main list and the extended list end
#[localized]
#[rocket::put("/", data = "<brackets>")]
pub async fn set_list_brackets(mut auth: Auth<ApiToken>, brackets: Json<ListBrackets>) -> Result<Status> {
    auth.require_permission(LIST_ADMINISTRATOR)?;

    let ListBrackets {
        list_size,
        extended_list_size,
    } = brackets.0;

    if !config::are_valid_brackets(list_size, extended_list_size) {
        return Err(DemonlistError::InvalidListBrackets.into());
    }

    config::save_brackets(list_size, extended_list_size, &mut auth.connection)
        .await
        .map_err(DemonlistError::from)?;

    auth.commit().await?;

    config::apply_brackets(list_size, extended_list_size);

    Ok(Status::NoContent)
}

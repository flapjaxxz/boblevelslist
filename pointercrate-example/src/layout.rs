//! Support for the "Layout+" list.
//!
//! Layout+ is a second, completely independent copy of the demonlist (its own demons, players, records,
//! scores and statistics). It is a second instance of the very same website that stores its data in the
//! `layout` database schema (see [`PointercratePool::init_layout`]) and shares the user accounts with the main
//! list. That instance never listens on a network port of its own: all requests below `/layout/` are handed to
//! it in-process by [`LayoutProxy`].
use pointercrate_core::pool::PointercratePool;
use pointercrate_core_api::error::Result;
use pointercrate_core_macros::localized;
use pointercrate_demonlist::{
    demon::{FullDemon, PostDemon},
    error::DemonlistError,
    LIST_MODERATOR,
};
use pointercrate_user::auth::ApiToken;
use pointercrate_user_api::auth::Auth;
use rocket::{
    data::{ByteUnit, Data},
    http::{Header, Method, Status},
    local::asynchronous::Client,
    response::Redirect,
    route::{Handler, Outcome},
    Request, Response, Route, State,
};
use std::{io::Cursor, net::SocketAddr, sync::Arc};

/// The prefix below which the Layout+ list is served.
const PREFIX: &str = "/layout";

/// Script injected into every HTML page of Layout+. The pages and scripts are shared with the main list and
/// contain absolute links (`/demonlist/...`, `/api/...`), so this makes them point into Layout+:
///
/// * requests to `/api/...` are sent to `/layout/api/...`
/// * links to `/something/` become `/layout/something/` (except `/static/`)
/// * links starting with `/main/` leave Layout+ again (`/main/demonlist/` is `/demonlist/` on the main list)
const INJECTED_SCRIPT: &str = r#"<script>
(function () {
  var B = "/layout";
  window.POINTERCRATE_BASE = B;
  function fix(u) {
    if (typeof u !== "string" || u.charAt(0) !== "/" || u.charAt(1) === "/") return u;
    if (u.indexOf("/static/") === 0 || u === B || u.indexOf(B + "/") === 0) return u;
    return B + u;
  }
  var open = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function () {
    var args = Array.prototype.slice.call(arguments);
    args[1] = fix(args[1]);
    return open.apply(this, args);
  };
  if (window.fetch) {
    var nativeFetch = window.fetch;
    window.fetch = function (input, init) {
      if (typeof input === "string") input = fix(input);
      return nativeFetch.call(this, input, init);
    };
  }
  function fixAnchors() {
    var links = document.querySelectorAll("a[href^='/']:not([data-lp])");
    for (var i = 0; i < links.length; i++) {
      var a = links[i];
      var href = a.getAttribute("href");
      a.setAttribute("data-lp", "1");
      if (href.indexOf("/main/") === 0) {
        a.setAttribute("href", href.substring(5));
      } else {
        a.setAttribute("href", fix(href));
      }
    }
  }
  new MutationObserver(fixAnchors).observe(document.documentElement, {
    childList: true,
    subtree: true,
    attributes: true,
    attributeFilter: ["href"],
  });
  document.addEventListener("DOMContentLoaded", fixAnchors);
})();
</script>"#;

/// Forwards every request below `/layout/` to the Layout+ instance of the website.
#[derive(Clone)]
pub struct LayoutProxy {
    client: Arc<Client>,
}

impl LayoutProxy {
    pub fn new(client: Client) -> Self {
        LayoutProxy { client: Arc::new(client) }
    }

    /// The routes to mount at [`PREFIX`]
    pub fn routes(self) -> Vec<Route> {
        [Method::Get, Method::Post, Method::Put, Method::Patch, Method::Delete]
            .into_iter()
            .map(|method| Route::new(method, "/<path..>", self.clone()))
            .collect()
    }

    pub fn mount_point() -> &'static str {
        PREFIX
    }
}

fn error_response(status: Status) -> Response<'static> {
    Response::build().status(status).finalize()
}

#[rocket::async_trait]
impl Handler for LayoutProxy {
    async fn handle<'r>(&self, request: &'r Request<'_>, data: Data<'r>) -> Outcome<'r> {
        // The path (and query) as the Layout+ instance sees it, i.e. without the /layout prefix
        let full_uri = request.uri().to_string();
        let inner_uri = match full_uri.strip_prefix(PREFIX) {
            Some("") => "/".to_string(),
            Some(rest) if rest.starts_with('/') || rest.starts_with('?') => {
                if rest.starts_with('?') {
                    format!("/{}", rest)
                } else {
                    rest.to_string()
                }
            },
            _ => full_uri.clone(),
        };

        let body = match data.open(ByteUnit::Mebibyte(4)).into_bytes().await {
            Ok(body) => body.into_inner(),
            Err(_) => return Outcome::from(request, error_response(Status::BadRequest)),
        };

        let mut inner_request = self.client.req(request.method(), inner_uri);

        for header in request.headers().iter() {
            let name = header.name().as_str().to_ascii_lowercase();

            if name == "host" || name == "content-length" {
                continue;
            }

            inner_request.add_header(Header::new(header.name().as_str().to_string(), header.value().to_string()));
        }

        if let Some(ip) = request.client_ip() {
            inner_request = inner_request.remote(SocketAddr::new(ip, 0));
        }

        inner_request.set_body(body);

        let inner_response = inner_request.dispatch().await;

        let status = inner_response.status();
        let is_html = inner_response
            .headers()
            .get_one("Content-Type")
            .map(|content_type| content_type.starts_with("text/html"))
            .unwrap_or(false);

        let mut builder = Response::build();
        builder.status(status);

        for header in inner_response.headers().iter() {
            let name = header.name().as_str();

            if name.eq_ignore_ascii_case("content-length") || name.eq_ignore_ascii_case("transfer-encoding") {
                continue;
            }

            let mut value = header.value().to_string();

            // Redirects inside Layout+ have to stay inside Layout+
            if name.eq_ignore_ascii_case("location") && value.starts_with('/') && !value.starts_with("//") && !value.starts_with(&format!("{}/", PREFIX)) {
                value = format!("{}{}", PREFIX, value);
            }

            builder.raw_header_adjoin(name.to_string(), value);
        }

        let mut bytes = inner_response.into_bytes().await.unwrap_or_default();

        if is_html {
            let html = String::from_utf8_lossy(&bytes).into_owned();

            let html = match html.find("<head>") {
                Some(index) => {
                    let (before, after) = html.split_at(index + "<head>".len());
                    format!("{}{}{}", before, INJECTED_SCRIPT, after)
                },
                None => format!("{}{}", INJECTED_SCRIPT, html),
            };

            bytes = html.into_bytes();
        }

        builder.sized_body(bytes.len(), Cursor::new(bytes));

        Outcome::from(request, builder.finalize())
    }
}

/// `/layout` (without a trailing slash) is not matched by the proxy routes above
#[rocket::get("/layout")]
pub fn layout_redirect() -> Redirect {
    Redirect::to("/layout/demonlist/")
}

/// The database pool for the Layout+ list, managed by the main list so that levels can be copied over
pub struct LayoutPool(pub PointercratePool);

/// Copies a level from the main list over to the Layout+ list.
///
/// This is a one-time copy of the level itself (name, level ID, requirement, video, verifier, publisher and
/// creators). Records are not copied, and afterwards the level on Layout+ is entirely independent of the one on
/// the main list.
///
/// The level is placed at the same position it has on the main list if that position is free on Layout+, and at
/// the bottom of Layout+ otherwise (Layout+ has no holes, so a position is only free if it is directly behind
/// the last level). Moving it somewhere else is done through the usual position editor.
#[localized]
#[rocket::post("/<demon_id>/layout/")]
pub async fn transfer_demon(demon_id: i32, mut auth: Auth<ApiToken>, layout_pool: &State<LayoutPool>) -> Result<Status> {
    auth.require_permission(LIST_MODERATOR)?;

    let demon = FullDemon::by_id(demon_id, &mut auth.connection).await?;

    let mut layout_connection = layout_pool.0.transaction().await?;

    if let Some(level_id) = demon.demon.level_id {
        let in_use: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM demons WHERE level_id = $1")
            .bind(level_id as i64)
            .fetch_one(&mut *layout_connection)
            .await
            .map_err(DemonlistError::from)?;

        if in_use > 0 {
            return Err(DemonlistError::LevelIdTaken.into());
        }
    }

    let level_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM demons")
        .fetch_one(&mut *layout_connection)
        .await
        .map_err(DemonlistError::from)?;

    // Layout+ has no holes, so the only position that can be free is the one directly behind its last level.
    // If the level's position on the main list happens to be that one, it keeps it; otherwise it goes to the
    // bottom. Either way that is the same position.
    let position = (level_count + 1) as i16;

    pointercrate_core::pool::audit_connection(&mut layout_connection, auth.user.user().id).await?;

    FullDemon::create_from(
        PostDemon {
            name: demon.demon.base.name.clone(),
            position,
            requirement: demon.demon.requirement,
            verifier: demon.demon.verifier.name.clone(),
            publisher: demon.demon.publisher.name.clone(),
            creators: demon.creators.iter().map(|creator| creator.name.clone()).collect(),
            video: demon.demon.video.clone(),
            level_id: demon.demon.level_id.map(|level_id| level_id as i64),
        },
        &mut layout_connection,
    )
    .await?;

    layout_connection.commit().await.map_err(DemonlistError::from)?;

    Ok(Status::NoContent)
}

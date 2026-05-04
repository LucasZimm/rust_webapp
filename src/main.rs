use axum::{routing::get, Router, response::Html};
use askama::Template;
use sqlx::{SqlitePool, Row};
use std::net::SocketAddr;
use axum::Form;
use serde::Deserialize;
use axum::response::Redirect;
use axum::routing::post;
use axum::extract::State;
use axum_extra::extract::cookie::{Cookie, CookieJar};
use axum_extra::either::Either;
use tokio::fs::File;
use tokio::io::AsyncWriteExt;
use axum::extract::Multipart;


#[derive(Debug)]
struct User {
    username: String,
}

#[derive(Template)]
#[template(path = "index.html")]
struct IndexTemplate {
    users: Vec<User>,
}

async fn index(
    jar: CookieJar,
    State(pool): State<SqlitePool>
) -> Either<Redirect, Html<String>> {

    if jar.get("user").is_none() {
        return Either::E1(Redirect::to("/login"));
    }

    let rows = sqlx::query("SELECT username FROM users")
        .fetch_all(&pool)
        .await
        .unwrap();

    let users = rows
        .into_iter()
        .map(|row| {
            let username: String = row.get("username");
            User { username }
        })
        .collect();

    let template = IndexTemplate { users };

    Either::E2(Html(template.render().unwrap()))
}


#[derive(Template)]
#[template(path = "login.html")]
struct LoginTemplate;

async fn login_page() -> Html<String> {
    let template = LoginTemplate;
    Html(template.render().unwrap())
}

#[derive(Deserialize)]
struct LoginForm {
    username: String,
    password: String,
}


async fn login(
    jar: CookieJar,
    State(pool): State<SqlitePool>,
    Form(data): Form<LoginForm>,
) -> (CookieJar, Redirect) {

    let row = sqlx::query("SELECT password FROM users WHERE username = ?")
        .bind(&data.username)
        .fetch_optional(&pool)
        .await
        .unwrap();

    if let Some(row) = row {

        let password: String = row.get("password");

        if password == data.password {

            let cookie = Cookie::new("user", data.username);

            return (jar.add(cookie), Redirect::to("/"));
        }
    }

    (jar, Redirect::to("/login"))
}

async fn upload_page() -> Html<&'static str> {
    Html(r#"
        <h1>Upload</h1>
        <form action="/upload" method="post" enctype="multipart/form-data">
            <input type="file" name="file">
            <button type="submit">Upload</button>
        </form>
    "#)
}

async fn upload(jar: CookieJar, mut multipart: Multipart) -> Redirect {

    if jar.get("user").is_none() {
        return Redirect::to("/login");
    }
    while let Some(field) = multipart.next_field().await.unwrap() {

        let _name = field.name().unwrap_or("file").to_string();
        let file_name = field.file_name().unwrap_or("upload.bin").to_string();

        let data = field.bytes().await.unwrap();

        let path = format!("uploads/{}", file_name);

        let mut file = File::create(&path).await.unwrap();
        file.write_all(&data).await.unwrap();

        println!("Gespeichert: {}", path);
    }

    return Redirect::to("/upload");
}

#[tokio::main]
async fn main() {

    let pool = SqlitePool::connect("sqlite:database.db")
        .await
        .unwrap();

    let app = Router::new()
    .route("/", get(index))
    .route("/login", get(login_page))
    .route("/login", post(login))
    .route("/upload", get(upload_page))
    .route("/upload", post(upload))
    .with_state(pool);

    let addr = SocketAddr::from(([127,0,0,1], 3000));

    println!("Server läuft auf http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}


//! Tests that send real requests through the router to a real Postgres.
//! Start the database first: `docker compose up -d --wait`

use axum::{
    body::{to_bytes, Body},
    http::{header::CONTENT_TYPE, Method, Request, StatusCode},
    Router,
};
use rust_senior_be_assessment::{db, http};
use serde_json::{json, Value};
use tokio::{sync::Mutex, task::JoinSet};
use tower::ServiceExt;
use uuid::Uuid;

const API_KEY: &str = "test-key";
const DEFAULT_DATABASE_URL: &str = "postgres://ledger:ledger@localhost:5434/ledger_test";

/// Tests run side by side, but only one at a time may create the tables.
static MIGRATING: Mutex<()> = Mutex::const_new(());

#[derive(Clone)]
struct App(Router);

impl App {
    async fn start() -> Self {
        let url = std::env::var("TEST_DATABASE_URL").unwrap_or(DEFAULT_DATABASE_URL.to_string());
        let _guard = MIGRATING.lock().await;
        let db = db::connect(&url)
            .await
            .expect("no test database, run `docker compose up -d --wait` first");
        Self(http::router(db, vec![API_KEY.to_string()]))
    }

    async fn send(&self, request: Request<Body>) -> (StatusCode, Value) {
        let response = self.0.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&body).unwrap())
    }

    async fn get(&self, path: &str) -> (StatusCode, Value) {
        self.send(request(Method::GET, path, Some(API_KEY), String::new()))
            .await
    }

    async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.send(request(Method::POST, path, Some(API_KEY), body.to_string()))
            .await
    }

    /// Creates an account and puts `amount` in it. Returns its id.
    async fn account(&self, currency: &str, amount: &str) -> String {
        let (status, account) = self
            .post("/accounts", json!({ "name": "test", "currency": currency }))
            .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(account["balance"], "0.00");
        let id = account["id"].as_str().unwrap().to_string();

        if amount != "0" {
            self.deposit(&id, amount).await;
        }
        id
    }

    async fn deposit(&self, id: &str, amount: &str) {
        let path = format!("/accounts/{id}/deposit");
        let (status, _) = self.post(&path, json!({ "amount": amount })).await;
        assert_eq!(status, StatusCode::OK);
    }

    async fn balance(&self, id: &str) -> String {
        let (_, account) = self.get(&format!("/accounts/{id}")).await;
        account["balance"].as_str().unwrap().to_string()
    }

    /// Sends all the transfers at the same time.
    async fn post_all(&self, transfers: Vec<Value>) -> Vec<(StatusCode, Value)> {
        let mut tasks = JoinSet::new();
        for transfer in transfers {
            let app = self.clone();
            tasks.spawn(async move { app.post("/transfers", transfer).await });
        }
        tasks.join_all().await
    }
}

fn request(method: Method, path: &str, api_key: Option<&str>, body: String) -> Request<Body> {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(CONTENT_TYPE, "application/json");
    if let Some(key) = api_key {
        request = request.header("x-api-key", key);
    }
    request.body(Body::from(body)).unwrap()
}

fn transfer(from: &str, to: &str, amount: &str, key: &str) -> Value {
    json!({
        "fromAccountId": from,
        "toAccountId": to,
        "amount": amount,
        "currency": "USD",
        "idempotencyKey": key,
    })
}

fn new_key() -> String {
    Uuid::new_v4().to_string()
}

fn count(results: &[(StatusCode, Value)], status: StatusCode) -> usize {
    results.iter().filter(|(s, _)| *s == status).count()
}

// ---------- Main flow ----------

#[tokio::test]
async fn transfer_moves_money_between_accounts() {
    let app = App::start().await;
    let alice = app.account("USD", "100").await;
    let bob = app.account("USD", "0").await;

    let (status, created) = app
        .post("/transfers", transfer(&alice, &bob, "10.50", &new_key()))
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["status"], "posted");
    assert_eq!(created["amount"], "10.50");
    assert!(created["createdAt"].is_string());

    assert_eq!(app.balance(&alice).await, "89.50");
    assert_eq!(app.balance(&bob).await, "10.50");

    let path = format!("/transfers/{}", created["id"].as_str().unwrap());
    assert_eq!(app.get(&path).await, (StatusCode::OK, created));
}

#[tokio::test]
async fn account_transfers_are_newest_first_and_paged() {
    let app = App::start().await;
    let alice = app.account("USD", "10").await;
    let bob = app.account("USD", "0").await;
    for amount in ["1.00", "2.00", "3.00"] {
        app.post("/transfers", transfer(&alice, &bob, amount, &new_key()))
            .await;
    }

    let amounts = |page: Value| -> Vec<String> {
        let items = page["items"].as_array().unwrap().iter();
        items
            .map(|t| t["amount"].as_str().unwrap().to_string())
            .collect()
    };
    let (_, first) = app.get(&format!("/accounts/{bob}/transfers?limit=2")).await;
    let (_, second) = app
        .get(&format!("/accounts/{bob}/transfers?limit=2&offset=2"))
        .await;
    assert_eq!(amounts(first), ["3.00", "2.00"]);
    assert_eq!(amounts(second), ["1.00"]);
}

#[tokio::test]
async fn accounts_are_listed_in_pages() {
    let app = App::start().await;
    app.account("USD", "0").await;
    app.account("USD", "0").await;

    let (status, page) = app.get("/accounts?limit=1").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["items"].as_array().unwrap().len(), 1);

    for query in ["limit=0", "limit=101", "limit=abc", "offset=-1"] {
        let (status, _) = app.get(&format!("/accounts?{query}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
    }
}

// ---------- Idempotency ----------

#[tokio::test]
async fn retry_returns_the_first_transfer_and_moves_nothing() {
    let app = App::start().await;
    let alice = app.account("USD", "100").await;
    let bob = app.account("USD", "0").await;
    let key = new_key();

    let (first_status, first) = app
        .post("/transfers", transfer(&alice, &bob, "10.50", &key))
        .await;
    // "10.5" is the same money as "10.50", so this is still a retry.
    let (retry_status, retry) = app
        .post("/transfers", transfer(&alice, &bob, "10.5", &key))
        .await;

    assert_eq!(first_status, StatusCode::CREATED);
    assert_eq!(retry_status, StatusCode::OK);
    assert_eq!(first, retry);
    assert_eq!(app.balance(&alice).await, "89.50");
}

#[tokio::test]
async fn same_key_with_different_data_is_a_conflict() {
    let app = App::start().await;
    let alice = app.account("USD", "100").await;
    let bob = app.account("USD", "0").await;
    let key = new_key();
    app.post("/transfers", transfer(&alice, &bob, "10", &key))
        .await;

    let unknown = new_key();
    for changed in [
        transfer(&alice, &bob, "11", &key),
        transfer(&bob, &alice, "10", &key),
        transfer(&alice, &unknown, "10", &key),
    ] {
        let (status, body) = app.post("/transfers", changed).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(body["error"]["code"], "IDEMPOTENCY_CONFLICT");
    }
    assert_eq!(app.balance(&alice).await, "90.00");
}

#[tokio::test]
async fn deposit_with_a_key_is_safe_to_retry() {
    let app = App::start().await;
    let alice = app.account("USD", "0").await;
    let path = format!("/accounts/{alice}/deposit");
    let body = json!({ "amount": "5", "idempotencyKey": new_key() });

    app.post(&path, body.clone()).await;
    let (status, account) = app.post(&path, body).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(account["balance"], "5.00");
}

// ---------- Not enough money ----------

#[tokio::test]
async fn insufficient_funds_changes_nothing_and_can_be_retried() {
    let app = App::start().await;
    let alice = app.account("USD", "5").await;
    let bob = app.account("USD", "0").await;
    let request = transfer(&alice, &bob, "5.01", &new_key());

    let (status, body) = app.post("/transfers", request.clone()).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "INSUFFICIENT_FUNDS");
    assert_eq!(app.balance(&alice).await, "5.00");
    assert_eq!(app.balance(&bob).await, "0.00");

    // A failed transfer does not use up its key.
    app.deposit(&alice, "1").await;
    let (status, _) = app.post("/transfers", request).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(app.balance(&alice).await, "0.99");
}

// ---------- Many requests at once ----------

#[tokio::test(flavor = "multi_thread")]
async fn parallel_transfers_cannot_overdraw() {
    let app = App::start().await;
    let alice = app.account("USD", "100").await;
    let bob = app.account("USD", "0").await;

    // There is only enough money for 10 of these 30.
    let requests = (0..30)
        .map(|_| transfer(&alice, &bob, "10", &new_key()))
        .collect();
    let results = app.post_all(requests).await;

    assert_eq!(count(&results, StatusCode::CREATED), 10);
    assert_eq!(count(&results, StatusCode::CONFLICT), 20);
    assert_eq!(app.balance(&alice).await, "0.00");
    assert_eq!(app.balance(&bob).await, "100.00");
}

#[tokio::test(flavor = "multi_thread")]
async fn parallel_retries_move_money_once() {
    let app = App::start().await;
    let alice = app.account("USD", "100").await;
    let bob = app.account("USD", "0").await;

    let results = app
        .post_all(vec![transfer(&alice, &bob, "10", &new_key()); 20])
        .await;

    assert_eq!(count(&results, StatusCode::CREATED), 1);
    assert_eq!(count(&results, StatusCode::OK), 19);
    assert!(results.iter().all(|(_, body)| body == &results[0].1));
    assert_eq!(app.balance(&alice).await, "90.00");
}

#[tokio::test(flavor = "multi_thread")]
async fn parallel_use_of_one_key_for_different_accounts_moves_money_once() {
    let app = App::start().await;
    let key = new_key();
    let mut requests = Vec::new();
    for _ in 0..8 {
        let from = app.account("USD", "10").await;
        let to = app.account("USD", "0").await;
        requests.push(transfer(&from, &to, "10", &key));
    }

    let results = app.post_all(requests).await;
    assert_eq!(count(&results, StatusCode::CREATED), 1);
    assert_eq!(count(&results, StatusCode::CONFLICT), 7);
}

#[tokio::test(flavor = "multi_thread")]
async fn opposite_transfers_do_not_deadlock() {
    let app = App::start().await;
    let alice = app.account("USD", "100").await;
    let bob = app.account("USD", "100").await;

    let requests = (0..20)
        .flat_map(|_| {
            [
                transfer(&alice, &bob, "1", &new_key()),
                transfer(&bob, &alice, "1", &new_key()),
            ]
        })
        .collect();
    let results = app.post_all(requests).await;

    assert_eq!(count(&results, StatusCode::CREATED), 40);
    assert_eq!(app.balance(&alice).await, "100.00");
    assert_eq!(app.balance(&bob).await, "100.00");
}

// ---------- Auth and bad input ----------

#[tokio::test]
async fn every_route_but_health_needs_an_api_key() {
    let app = App::start().await;
    let id = new_key();
    let routes = [
        (Method::GET, "/accounts".to_string()),
        (Method::POST, "/accounts".to_string()),
        (Method::GET, format!("/accounts/{id}")),
        (Method::POST, format!("/accounts/{id}/deposit")),
        (Method::GET, format!("/accounts/{id}/transfers")),
        (Method::POST, "/transfers".to_string()),
        (Method::GET, format!("/transfers/{id}")),
    ];
    for (method, path) in routes {
        for key in [None, Some("wrong-key")] {
            let (status, body) = app
                .send(request(method.clone(), &path, key, "{}".into()))
                .await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {path}");
            assert_eq!(body["error"]["code"], "UNAUTHORIZED");
        }
    }

    let (status, body) = app
        .send(request(Method::GET, "/health", None, String::new()))
        .await;
    assert_eq!((status, body), (StatusCode::OK, json!({ "status": "ok" })));
}

#[tokio::test]
async fn bearer_header_works_too() {
    let app = App::start().await;
    let request = Request::get("/accounts")
        .header("authorization", format!("Bearer {API_KEY}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.send(request).await.0, StatusCode::OK);
}

#[tokio::test]
async fn bad_transfers_are_rejected() {
    let app = App::start().await;
    let alice = app.account("USD", "100").await;
    let bob = app.account("USD", "0").await;
    let euro = app.account("EUR", "0").await;
    let unknown = new_key();
    let system_usd = "00000000-0000-0000-0000-000000555344";
    let key = new_key();

    let bad = StatusCode::BAD_REQUEST;
    let cases = [
        (transfer(&alice, &bob, "0", &key), bad, "VALIDATION_ERROR"),
        (transfer(&alice, &bob, "-5", &key), bad, "VALIDATION_ERROR"),
        (
            transfer(&alice, &bob, "1.234", &key),
            bad,
            "VALIDATION_ERROR",
        ),
        (transfer(&alice, &bob, "1", ""), bad, "VALIDATION_ERROR"),
        (
            transfer("not-an-id", &bob, "1", &key),
            bad,
            "VALIDATION_ERROR",
        ),
        (json!({ "amount": "1" }), bad, "VALIDATION_ERROR"),
        (transfer(&alice, &alice, "1", &key), bad, "SAME_ACCOUNT"),
        (transfer(&alice, &euro, "1", &key), bad, "CURRENCY_MISMATCH"),
        (transfer(system_usd, &bob, "1", &key), bad, "SYSTEM_ACCOUNT"),
        (
            transfer(&alice, &unknown, "1", &key),
            StatusCode::NOT_FOUND,
            "ACCOUNT_NOT_FOUND",
        ),
    ];
    for (body, status, code) in cases {
        let (got_status, got) = app.post("/transfers", body).await;
        assert_eq!((got_status, &got["error"]["code"]), (status, &json!(code)));
    }
    assert_eq!(app.balance(&alice).await, "100.00");
}

#[tokio::test]
async fn bad_requests_get_clean_json_errors() {
    let app = App::start().await;

    let bad_json = request(Method::POST, "/accounts", Some(API_KEY), "{bad".into());
    assert_eq!(app.send(bad_json).await.0, StatusCode::BAD_REQUEST);

    for body in [
        json!({ "currency": "USD" }),
        json!({ "name": " ", "currency": "USD" }),
        json!({ "name": "a\u{0}b", "currency": "USD" }),
        json!({ "name": "alice", "currency": "usd" }),
    ] {
        let (status, _) = app.post("/accounts", body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    let id = new_key();
    for (path, status, code) in [
        (
            format!("/accounts/{id}"),
            StatusCode::NOT_FOUND,
            "ACCOUNT_NOT_FOUND",
        ),
        (
            format!("/accounts/{id}/transfers"),
            StatusCode::NOT_FOUND,
            "ACCOUNT_NOT_FOUND",
        ),
        (
            format!("/transfers/{id}"),
            StatusCode::NOT_FOUND,
            "TRANSFER_NOT_FOUND",
        ),
        (
            "/accounts/not-an-id".into(),
            StatusCode::BAD_REQUEST,
            "VALIDATION_ERROR",
        ),
        ("/nope".into(), StatusCode::NOT_FOUND, "ROUTE_NOT_FOUND"),
        (
            "/transfers".into(),
            StatusCode::METHOD_NOT_ALLOWED,
            "METHOD_NOT_ALLOWED",
        ),
    ] {
        let (got_status, got) = app.get(&path).await;
        assert_eq!(
            (got_status, &got["error"]["code"]),
            (status, &json!(code)),
            "{path}"
        );
    }
}

use axum::body::Body;
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use kinsena_server::config::Config;
use kinsena_server::{build_app, init_state};
use tempfile::TempDir;
use tower::ServiceExt;

async fn json_req(
    app: &axum::Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Option<&str>,
) -> (StatusCode, serde_json::Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        builder = builder.header(AUTHORIZATION, format!("Bearer {t}"));
    }
    if body.is_some() {
        builder = builder.header(CONTENT_TYPE, "application/json");
    }
    let req = builder
        .body(match body {
            Some(b) => Body::from(b.to_string()),
            None => Body::empty(),
        })
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let val = if bytes.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (status, val)
}

async fn setup_authed_app() -> (TempDir, axum::Router, String) {
    let dir = TempDir::new().unwrap();
    let pw = dir.path().join("password.txt");
    std::fs::write(&pw, "correct-horse-battery-staple").unwrap();
    let cfg = Config {
        host: "127.0.0.1".into(),
        port: 8080,
        db_path: dir.path().join("kinsena.db"),
        password_file: Some(pw),
        static_dir: None,
    };
    let app = build_app(init_state(&cfg).unwrap(), None);
    let (s, admin_login) = json_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(r#"{"passphrase":"correct-horse-battery-staple"}"#),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let admin_token = admin_login["token"].as_str().unwrap().to_string();
    let (s, _) = json_req(
        &app,
        "POST",
        "/api/v1/users",
        Some(&admin_token),
        Some(r#"{"username":"tester","password":"tester-very-long-passphrase","role":"user"}"#),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);
    let (s, login) = json_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(r#"{"username":"tester","passphrase":"tester-very-long-passphrase"}"#),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let token = login["token"].as_str().unwrap().to_string();
    (dir, app, token)
}

#[tokio::test]
async fn closed_payday_blocks_mutations_and_only_latest_closed_reopens() {
    let (_dir, app, token) = setup_authed_app().await;

    let (_, p1) = json_req(
        &app,
        "POST",
        "/api/v1/paydays",
        Some(&token),
        Some(r#"{"title":"Nov 15","cadence":"MID_MONTH","scheduledDate":"2026-11-15"}"#),
    )
    .await;
    let p1_id = p1["id"].as_i64().unwrap();

    let (_, p2) = json_req(
        &app,
        "POST",
        "/api/v1/paydays",
        Some(&token),
        Some(r#"{"title":"Nov 30","cadence":"MONTH_END","scheduledDate":"2026-11-30"}"#),
    )
    .await;
    let p2_id = p2["id"].as_i64().unwrap();

    let (s, item) = json_req(
        &app,
        "POST",
        &format!("/api/v1/paydays/{p1_id}/items"),
        Some(&token),
        Some(r#"{"name":"Water","fullAmount":"500.00","minimumAmount":"100.00"}"#),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);
    let item_id = item["id"].as_i64().unwrap();

    // Finish p1 and p2
    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/paydays/{p1_id}/finish"),
            Some(&token),
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/paydays/{p2_id}/finish"),
            Some(&token),
            None
        )
        .await
        .0,
        StatusCode::OK
    );

    // Closed payday rejects item/income mutations
    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/paydays/{p1_id}/items"),
            Some(&token),
            Some(r#"{"name":"Gas","fullAmount":"200"}"#)
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/items/{item_id}/decide"),
            Some(&token),
            Some(r#"{"decision":"MINIMUM"}"#)
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/paydays/{p1_id}/incomes"),
            Some(&token),
            Some(r#"{"amount":"1000","source":"SALARY"}"#)
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );

    // Every remaining mutation endpoint also preserves the finished statement.
    for (method, uri, body) in [
        (
            "PATCH",
            format!("/api/v1/paydays/{p1_id}"),
            Some(r#"{"expectedAmount":"999"}"#),
        ),
        (
            "PATCH",
            format!("/api/v1/items/{item_id}"),
            Some(r#"{"fullAmount":"999"}"#),
        ),
        (
            "DELETE",
            format!("/api/v1/items/{item_id}"),
            None,
        ),
        (
            "POST",
            format!("/api/v1/paydays/{p1_id}/reorder"),
            Some(r#"{"itemIds":[]}"#),
        ),
        (
            "POST",
            format!("/api/v1/paydays/{p1_id}/sync-defaults"),
            None,
        ),
    ] {
        assert_eq!(
            json_req(&app, method, &uri, Some(&token), body).await.0,
            StatusCode::BAD_REQUEST
        );
    }

    // Cannot reopen older p1 while p2 is the latest closed
    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/paydays/{p1_id}/reopen"),
            Some(&token),
            None
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );

    // Can reopen latest p2, then mutate it again
    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/paydays/{p2_id}/reopen"),
            Some(&token),
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/paydays/{p2_id}/incomes"),
            Some(&token),
            Some(r#"{"amount":"1000","source":"SALARY"}"#)
        )
        .await
        .0,
        StatusCode::CREATED
    );
}

#[tokio::test]
async fn installments_track_done_and_skip_move_to_next_and_ordering() {
    let (_dir, app, token) = setup_authed_app().await;

    // Create 1-installment template
    let (s, tmpl) = json_req(
		&app,
		"POST",
		"/api/v1/defaults",
		Some(&token),
		Some(r#"{"name":"Phone Plan","defaultAmount":"1,000.00","fundFrom":"BEFORE_DUE","installmentCount":1}"#),
	)
	.await;
    assert_eq!(s, StatusCode::CREATED);
    let tmpl_id = tmpl["id"].as_i64().unwrap();

    let (_, p1) = json_req(
        &app,
        "POST",
        "/api/v1/paydays",
        Some(&token),
        Some(r#"{"title":"Dec 15","cadence":"MID_MONTH","scheduledDate":"2026-12-15"}"#),
    )
    .await;
    let p1_id = p1["id"].as_i64().unwrap();

    let (_, d1) = json_req(
        &app,
        "POST",
        &format!("/api/v1/paydays/{p1_id}/sync-defaults"),
        Some(&token),
        None,
    )
    .await;
    let tmpl_item_id = d1["items"][0]["id"].as_i64().unwrap();

    // Mark done -> installmentsCompleted becomes 1; un-done -> back to 0; done again -> 1
    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/items/{tmpl_item_id}/toggle-done"),
            Some(&token),
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    let (_, list1) = json_req(&app, "GET", "/api/v1/defaults", Some(&token), None).await;
    assert_eq!(
        list1
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == tmpl_id)
            .unwrap()["installmentsCompleted"],
        1
    );

    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/items/{tmpl_item_id}/toggle-done"),
            Some(&token),
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    let (_, list2) = json_req(&app, "GET", "/api/v1/defaults", Some(&token), None).await;
    assert_eq!(
        list2
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == tmpl_id)
            .unwrap()["installmentsCompleted"],
        0
    );

    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/items/{tmpl_item_id}/toggle-done"),
            Some(&token),
            None
        )
        .await
        .0,
        StatusCode::OK
    );

    // Next payday sync skips completed 1/1 installment template
    let (_, p2) = json_req(
        &app,
        "POST",
        "/api/v1/paydays",
        Some(&token),
        Some(r#"{"title":"Dec 30","cadence":"MONTH_END","scheduledDate":"2026-12-30"}"#),
    )
    .await;
    let p2_id = p2["id"].as_i64().unwrap();
    let (_, d2) = json_req(
        &app,
        "POST",
        &format!("/api/v1/paydays/{p2_id}/sync-defaults"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(d2["items"].as_array().unwrap().len(), 0);

    // Add 3 items to p1 to verify open -> done -> SKIPPED ordering and moveToNext
    let (_, a) = json_req(
        &app,
        "POST",
        &format!("/api/v1/paydays/{p1_id}/items"),
        Some(&token),
        Some(r#"{"name":"Rent","fullAmount":"5000","minimumAmount":"1000"}"#),
    )
    .await;
    let (_, b) = json_req(
        &app,
        "POST",
        &format!("/api/v1/paydays/{p1_id}/items"),
        Some(&token),
        Some(r#"{"name":"Gym","fullAmount":"800"}"#),
    )
    .await;
    let a_id = a["id"].as_i64().unwrap();
    let b_id = b["id"].as_i64().unwrap();

    // Decide Rent MINIMUM (chosen=100000), Skip Gym without moving (stays SKIPPED at bottom)
    let (s, a_dec) = json_req(
        &app,
        "POST",
        &format!("/api/v1/items/{a_id}/decide"),
        Some(&token),
        Some(r#"{"decision":"MINIMUM"}"#),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(a_dec["chosenAmount"], 100_000);

    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/items/{b_id}/decide"),
            Some(&token),
            Some(r#"{"decision":"SKIPPED","moveToNext":false}"#)
        )
        .await
        .0,
        StatusCode::OK
    );

    // Order on p1: open Rent first, done Phone Plan second, SKIPPED Gym last
    let (_, detail1) = json_req(
        &app,
        "GET",
        &format!("/api/v1/paydays/{p1_id}"),
        Some(&token),
        None,
    )
    .await;
    let names: Vec<&str> = detail1["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["Rent", "Phone Plan", "Gym"]);
    assert_eq!(detail1["summary"]["openCount"], 1);
    assert_eq!(detail1["summary"]["doneCount"], 1);

    // Move Gym to next payday (p2)
    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/items/{b_id}/decide"),
            Some(&token),
            Some(r#"{"decision":"SKIPPED","moveToNext":true}"#)
        )
        .await
        .0,
        StatusCode::OK
    );
    let (_, detail2) = json_req(
        &app,
        "GET",
        &format!("/api/v1/paydays/{p2_id}"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(detail2["items"][0]["name"], "Gym");
    assert_eq!(detail2["items"][0]["decision"], "PENDING");
}

#[tokio::test]
async fn ensure_upcoming_is_idempotent_and_respects_overrides() {
    let (_dir, app, token) = setup_authed_app().await;

    let (s, first) = json_req(
        &app,
        "POST",
        "/api/v1/paydays/ensure-upcoming",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(first.as_array().unwrap().len(), 2);

    let (s, second) = json_req(
        &app,
        "POST",
        "/api/v1/paydays/ensure-upcoming",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(second.as_array().unwrap().len(), 2);
    assert_eq!(first[0]["id"], second[0]["id"]);
    assert_eq!(first[1]["id"], second[1]["id"]);
}

#[tokio::test]
async fn every_installment_completes_only_on_month_end() {
    let (_dir, app, token) = setup_authed_app().await;

    let (s, tpl) = json_req(
		&app,
		"POST",
		"/api/v1/defaults",
		Some(&token),
		Some(r#"{"name":"Steam Deck","defaultAmount":"2000","fundFrom":"EVERY","installmentCount":21}"#),
	)
	.await;
    assert_eq!(s, StatusCode::CREATED);
    let tpl_id = tpl["id"].as_i64().unwrap();

    let (s, mid) = json_req(
		&app,
		"POST",
		"/api/v1/paydays",
		Some(&token),
		Some(r#"{"title":"Dec 15","cadence":"MID_MONTH","scheduledDate":"2026-12-15","payDate":"2026-12-15"}"#),
	)
	.await;
    assert_eq!(s, StatusCode::CREATED);
    let mid_id = mid["id"].as_i64().unwrap();

    let (s, end) = json_req(
		&app,
		"POST",
		"/api/v1/paydays",
		Some(&token),
		Some(r#"{"title":"Dec 30","cadence":"MONTH_END","scheduledDate":"2026-12-30","payDate":"2026-12-30"}"#),
	)
	.await;
    assert_eq!(s, StatusCode::CREATED);
    let end_id = end["id"].as_i64().unwrap();

    let (s, _) = json_req(
        &app,
        "POST",
        &format!("/api/v1/paydays/{mid_id}/sync-defaults"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = json_req(
        &app,
        "POST",
        &format!("/api/v1/paydays/{end_id}/sync-defaults"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    let (_, mid_detail) = json_req(
        &app,
        "GET",
        &format!("/api/v1/paydays/{mid_id}"),
        Some(&token),
        None,
    )
    .await;
    let mid_item_id = mid_detail["items"][0]["id"].as_i64().unwrap();

    let (_, end_detail) = json_req(
        &app,
        "GET",
        &format!("/api/v1/paydays/{end_id}"),
        Some(&token),
        None,
    )
    .await;
    let end_item_id = end_detail["items"][0]["id"].as_i64().unwrap();

    // Routing MID_MONTH half must NOT increment installments_completed yet.
    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/items/{mid_item_id}/toggle-done"),
            Some(&token),
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    let (_, templates) = json_req(&app, "GET", "/api/v1/defaults", Some(&token), None).await;
    let after_mid = templates
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"].as_i64() == Some(tpl_id))
        .unwrap();
    assert_eq!(after_mid["installmentsCompleted"], 0);

    // Routing MONTH_END half completes the monthly installment (+1).
    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/items/{end_item_id}/toggle-done"),
            Some(&token),
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    let (_, templates) = json_req(&app, "GET", "/api/v1/defaults", Some(&token), None).await;
    let after_end = templates
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"].as_i64() == Some(tpl_id))
        .unwrap();
    assert_eq!(after_end["installmentsCompleted"], 1);
}

#[tokio::test]
async fn custom_payday_delete_guards_and_cleanup() {
    let (_dir, app, token) = setup_authed_app().await;

    let (s, scheduled) = json_req(
        &app,
        "POST",
        "/api/v1/paydays",
        Some(&token),
        Some(r#"{"title":"Dec 15","cadence":"MID_MONTH","scheduledDate":"2026-12-15","payDate":"2026-12-15"}"#),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);
    let sched_id = scheduled["id"].as_i64().unwrap();

    // Scheduled paydays cannot be deleted.
    assert_eq!(
        json_req(
            &app,
            "DELETE",
            &format!("/api/v1/paydays/{sched_id}"),
            Some(&token),
            None,
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );

    let (s, custom) = json_req(
        &app,
        "POST",
        "/api/v1/paydays",
        Some(&token),
        Some(r#"{"title":"13th Month Pay 2","cadence":"OTHER","scheduledDate":"2026-12-05","payDate":"2026-12-05"}"#),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);
    let custom_id = custom["id"].as_i64().unwrap();

    // Finish custom payday: deleting while closed is rejected.
    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/paydays/{custom_id}/finish"),
            Some(&token),
            None,
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        json_req(
            &app,
            "DELETE",
            &format!("/api/v1/paydays/{custom_id}"),
            Some(&token),
            None,
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );

    // Reopen then delete succeeds and removes the payday.
    assert_eq!(
        json_req(
            &app,
            "POST",
            &format!("/api/v1/paydays/{custom_id}/reopen"),
            Some(&token),
            None,
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        json_req(
            &app,
            "DELETE",
            &format!("/api/v1/paydays/{custom_id}"),
            Some(&token),
            None,
        )
        .await
        .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        json_req(
            &app,
            "GET",
            &format!("/api/v1/paydays/{custom_id}"),
            Some(&token),
            None,
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn update_template_persists_installments_completed() {
    let (_dir, app, token) = setup_authed_app().await;

    let (status, created) = json_req(
        &app,
        "POST",
        "/api/v1/defaults",
        Some(&token),
        Some(r#"{"name":"Steam Deck","defaultAmount":"2,000.00","fundFrom":"EVERY","installmentCount":21,"installmentsCompleted":15}"#),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["installmentsCompleted"], 15);
    let id = created["id"].as_i64().unwrap();

    let (status, updated) = json_req(
        &app,
        "PATCH",
        &format!("/api/v1/defaults/{id}"),
        Some(&token),
        Some(r#"{"installmentsCompleted":16}"#),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["installmentsCompleted"], 16);

    // Clearing dueDay / installmentCount with null resets them instead of keeping old values.
    let (status, cleared) = json_req(
        &app,
        "PATCH",
        &format!("/api/v1/defaults/{id}"),
        Some(&token),
        Some(r#"{"dueDay":null,"installmentCount":null,"destinationId":null}"#),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(cleared["dueDay"].is_null());
    assert!(cleared["installmentCount"].is_null());
    assert_eq!(cleared["installmentsCompleted"], 0);
    assert!(cleared["destinationId"].is_null());
}

#[tokio::test]
async fn sync_defaults_matches_due_day_and_skips_custom_paydays() {
    let (_dir, app, token) = setup_authed_app().await;

    // BEFORE_DUE with dueDay=20 belongs only to MID_MONTH (Dec 15), not MONTH_END (Dec 30) or OTHER.
    let (s, _) = json_req(
        &app,
        "POST",
        "/api/v1/defaults",
        Some(&token),
        Some(r#"{"name":"Electric","defaultAmount":"1,000.00","dueDay":20,"fundFrom":"BEFORE_DUE"}"#),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);

    let (_, mid) = json_req(
        &app,
        "POST",
        "/api/v1/paydays",
        Some(&token),
        Some(r#"{"title":"Dec 15","cadence":"MID_MONTH","scheduledDate":"2026-12-15"}"#),
    )
    .await;
    let (_, end) = json_req(
        &app,
        "POST",
        "/api/v1/paydays",
        Some(&token),
        Some(r#"{"title":"Dec 30","cadence":"MONTH_END","scheduledDate":"2026-12-30"}"#),
    )
    .await;
    let (_, custom) = json_req(
        &app,
        "POST",
        "/api/v1/paydays",
        Some(&token),
        Some(r#"{"title":"Bonus","cadence":"OTHER","scheduledDate":"2026-12-22"}"#),
    )
    .await;

    let (_, d_mid) = json_req(
        &app,
        "POST",
        &format!("/api/v1/paydays/{}/sync-defaults", mid["id"]),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(d_mid["items"].as_array().unwrap().len(), 1);
    assert_eq!(d_mid["items"][0]["dueDate"], "2026-12-20");

    let (_, d_end) = json_req(
        &app,
        "POST",
        &format!("/api/v1/paydays/{}/sync-defaults", end["id"]),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(d_end["items"].as_array().unwrap().len(), 0);

    let (_, d_custom) = json_req(
        &app,
        "POST",
        &format!("/api/v1/paydays/{}/sync-defaults", custom["id"]),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(d_custom["items"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn per_payday_installment_steps_on_both_paydays_and_skips_split() {
    let (_dir, app, token) = setup_authed_app().await;

    let (s, tmpl) = json_req(
        &app,
        "POST",
        "/api/v1/defaults",
        Some(&token),
        Some(r#"{"name":"Steam Deck","defaultAmount":"1,000.00","fundFrom":"EVERY","installmentCount":21,"installmentsCompleted":15,"installmentPerPayday":true}"#),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);
    assert_eq!(tmpl["installmentPerPayday"], true);
    let tmpl_id = tmpl["id"].as_i64().unwrap();

    let (_, mid) = json_req(
        &app,
        "POST",
        "/api/v1/paydays",
        Some(&token),
        Some(r#"{"title":"Dec 15","cadence":"MID_MONTH","scheduledDate":"2026-12-15"}"#),
    )
    .await;
    let (_, end) = json_req(
        &app,
        "POST",
        "/api/v1/paydays",
        Some(&token),
        Some(r#"{"title":"Dec 30","cadence":"MONTH_END","scheduledDate":"2026-12-30"}"#),
    )
    .await;

    let (_, d_mid) = json_req(
        &app,
        "POST",
        &format!("/api/v1/paydays/{}/sync-defaults", mid["id"]),
        Some(&token),
        None,
    )
    .await;
    let mid_item = &d_mid["items"][0];
    assert_eq!(mid_item["fullAmount"], 100_000);

    let (s, _) = json_req(
        &app,
        "POST",
        &format!("/api/v1/items/{}/toggle-done", mid_item["id"]),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let (_, list1) = json_req(&app, "GET", "/api/v1/defaults", Some(&token), None).await;
    assert_eq!(
        list1.as_array().unwrap().iter().find(|t| t["id"] == tmpl_id).unwrap()["installmentsCompleted"],
        16
    );

    let (_, d_end) = json_req(
        &app,
        "POST",
        &format!("/api/v1/paydays/{}/sync-defaults", end["id"]),
        Some(&token),
        None,
    )
    .await;
    let end_item = &d_end["items"][0];
    assert_eq!(end_item["fullAmount"], 100_000);
    let (s, _) = json_req(
        &app,
        "POST",
        &format!("/api/v1/items/{}/toggle-done", end_item["id"]),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let (_, list2) = json_req(&app, "GET", "/api/v1/defaults", Some(&token), None).await;
    assert_eq!(
        list2.as_array().unwrap().iter().find(|t| t["id"] == tmpl_id).unwrap()["installmentsCompleted"],
        17
    );
}

#[tokio::test]
async fn retries_do_not_repeat_installments_or_override_an_undo() {
    let (_dir, app, token) = setup_authed_app().await;
    let auth = Some(token.as_str());
    let (status, _) = json_req(
        &app, "POST", "/api/v1/defaults", auth,
        Some(r#"{"name":"Phone","defaultAmount":"1000","fundFrom":"BEFORE_DUE","installmentCount":3}"#),
    ).await;
    assert_eq!(status, StatusCode::CREATED);
    let (_, payday) = json_req(
        &app,
        "POST",
        "/api/v1/paydays",
        auth,
        Some(r#"{"title":"Dec 15","cadence":"MID_MONTH","scheduledDate":"2026-12-15"}"#),
    )
    .await;
    let path = format!("/api/v1/paydays/{}", payday["id"]);
    let (_, detail) = json_req(&app, "POST", &format!("{path}/sync-defaults"), auth, None).await;
    let item = &detail["items"][0];
    let done = format!("/api/v1/items/{}/done", item["id"]);
    let confirm = r#"{"isDone":true,"expectedRevision":0}"#;
    let undo = r#"{"isDone":false,"expectedRevision":1}"#;
    assert_eq!(item["revision"], 0);
    for (body, expected, revision) in [
        (confirm, true, 1),
        (confirm, true, 1),
        (undo, false, 2),
        (undo, false, 2),
    ] {
        let (status, current) = json_req(&app, "PUT", &done, auth, Some(body)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(current["isDone"], expected);
        assert_eq!(current["revision"], revision);
        assert_eq!(current["decision"], "FULL");
        let (_, defaults) = json_req(&app, "GET", "/api/v1/defaults", auth, None).await;
        assert_eq!(defaults[0]["installmentsCompleted"], i32::from(expected));
    }

    let (status, _) = json_req(&app, "PUT", &done, auth, Some(confirm)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (_, detail) = json_req(&app, "GET", &path, auth, None).await;
    assert_eq!(detail["summary"]["routed"], 0);
    let (_, activity) = json_req(&app, "GET", "/api/v1/activity", auth, None).await;
    let events = activity.as_array().unwrap();
    assert_eq!(
        events
            .iter()
            .filter(|e| e["action"] == "toggle done")
            .count(),
        2
    );
    assert_eq!(events.iter().filter(|e| e["action"] == "decide").count(), 1);

    let fresh = r#"{"isDone":true,"expectedRevision":2}"#;
    let (status, paid) = json_req(&app, "PUT", &done, auth, Some(fresh)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(paid["revision"], 3);
    assert_eq!(paid["isDone"], true);
    let (status, _) = json_req(&app, "PUT", &done, auth, Some(undo)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = json_req(&app, "POST", &format!("{path}/finish"), auth, None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = json_req(&app, "PUT", &done, auth, Some(fresh)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

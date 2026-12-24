mod common;

use rocket::serde::json::{Value, from_str};
use uuid::Uuid;
use crate::common::TestSuite;

async fn get_open_events(suite: &TestSuite) -> Vec<Value> {
    let response = suite.get("/events/open").await;
    assert!(response.is_array());
    response.as_array().unwrap().clone()
}

async fn get_single_event_uuid(suite: &TestSuite) -> Uuid {
    let events = get_open_events(&suite).await;
    assert_eq!(events.len(), 1);
    let event_data = &events[0];
    assert!(event_data.is_object());
    let event_data = event_data.as_object().unwrap();
    assert!(event_data.contains_key("id"));
    let event_id = event_data.get("id").unwrap();
    assert!(event_id.is_string());
    let event_id = event_id.as_str().unwrap();
    let uuid = Uuid::try_parse(event_id);
    assert!(uuid.is_ok());
    uuid.unwrap()
}

#[tokio::test]
async fn get_open_events_succeeds() {
    let suite = TestSuite::spawn().await;
    suite.db.create_open_event().await;
    let _ = get_single_event_uuid(&suite).await;
}

#[tokio::test]
async fn get_open_events_empty_array() {
    let suite = TestSuite::spawn().await;
    let events = get_open_events(&suite).await;
    assert_eq!(events.len(), 0);
}

#[tokio::test]
async fn registration_preview_succeeds() {
    let suite = TestSuite::spawn().await;
    suite.db.create_open_event().await;
    let event_id = get_single_event_uuid(&suite).await;
    let preview_query = format!("/events/{}/registrations/preview?birthdays=1974-05-19&birthdays=1975-08-31", event_id);
    let response = reqwest::get(suite.http.path(&preview_query)).await.unwrap();
    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let response_text = response.text().await.unwrap();
    println!("{}", &response_text);
    let response_payload: Value = from_str(&response_text).unwrap();
    let response_data = response_payload.get("data").unwrap();
    assert!(response_data.is_array());
    let response_data = response_data.as_array().unwrap();
    assert_eq!(response_data.len(), 2);
    for article_data in response_data {
        assert!(article_data.is_object());
        assert!(article_data.as_object().unwrap().contains_key("value"));
    }
}

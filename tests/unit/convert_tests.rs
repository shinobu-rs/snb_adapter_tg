use super::convert_update;
use snb_core::event::{ChatType, ContentItem, EventType};

fn update(json: &str) -> frankenstein::updates::Update {
    serde_json::from_str(json).expect("test update JSON must parse")
}

#[test]
fn converts_supergroup_text_message() {
    let ev = convert_update(&update(
        r#"{"update_id":1,"message":{
            "message_id":42,"date":0,
            "chat":{"id":-1001234,"type":"supergroup","title":"T","username":"tchan"},
            "from":{"id":7,"is_bot":false,"first_name":"你","last_name":"好","language_code":"zh-hans","is_premium":true},
            "text":"hello"}}"#,
    ))
    .expect("event");
    assert!(matches!(ev.event_type, EventType::Message));
    let msg = ev.message.expect("message");
    assert_eq!(msg.chat.id, "-1001234");
    assert_eq!(msg.chat.kind, Some(ChatType::Group));
    assert_eq!(msg.chat.extra["raw_kind"], "supergroup");
    let sender = msg.sender.expect("sender");
    assert_eq!(sender.id, "7");
    assert_eq!(sender.display_name.as_deref(), Some("你 好"));
    assert_eq!(sender.extra["is_premium"], "true");
    assert_eq!(msg.id.as_deref(), Some("42"));
}

#[test]
fn extracts_command_with_cjk_prefix_via_utf16_offsets() {
    // "你好 /start@my_bot arg": bot_command entity at UTF-16 (3,13).
    let ev = convert_update(&update(
        r#"{"update_id":1,"message":{
            "message_id":1,"date":0,
            "chat":{"id":5,"type":"private"},
            "from":{"id":7,"is_bot":false,"first_name":"u"},
            "text":"你好 /start@my_bot arg",
            "entities":[{"type":"bot_command","offset":3,"length":13}]}}"#,
    ))
    .expect("event");
    assert!(matches!(ev.event_type, EventType::Command));
    let cmd = ev.command.expect("command");
    assert_eq!(cmd.cmd, "start");
    assert_eq!(cmd.args, "arg");
}

#[test]
fn collects_mentions_after_emoji() {
    // "🤝🤝 @alice ok": mention entity at UTF-16 (5,6).
    let ev = convert_update(&update(
        r#"{"update_id":1,"message":{
            "message_id":1,"date":0,
            "chat":{"id":5,"type":"private"},
            "text":"🤝🤝 @alice ok",
            "entities":[{"type":"mention","offset":5,"length":6}]}}"#,
    ))
    .expect("event");
    assert_eq!(ev.message.expect("message").at, vec!["@alice"]);
}

#[test]
fn caption_command_on_media_message() {
    let ev = convert_update(&update(
        r#"{"update_id":1,"message":{
            "message_id":1,"date":0,
            "chat":{"id":5,"type":"private"},
            "document":{"file_id":"F1","file_unique_id":"U1","file_name":"a.zip"},
            "caption":"/extract now",
            "caption_entities":[{"type":"bot_command","offset":0,"length":8}]}}"#,
    ))
    .expect("event");
    assert!(matches!(ev.event_type, EventType::Command));
    assert_eq!(ev.command.expect("command").cmd, "extract");
    let content = ev.message.expect("message").content;
    assert!(content.iter().any(|c| matches!(c, ContentItem::File { file_id: Some(id), .. } if id == "F1")));
}

#[test]
fn guest_message_routes_as_message() {
    let ev = convert_update(&update(
        r#"{"update_id":1,"guest_message":{
            "message_id":9,"date":0,
            "chat":{"id":5,"type":"private"},
            "text":"hi"}}"#,
    ))
    .expect("event");
    assert!(matches!(ev.event_type, EventType::Message));
    assert_eq!(ev.data, "GuestMessage");
}

#[test]
fn chat_join_request_passes_through_with_query_id() {
    let ev = convert_update(&update(
        r#"{"update_id":1,"chat_join_request":{
            "chat":{"id":-100,"type":"supergroup"},
            "from":{"id":7,"is_bot":false,"first_name":"u"},
            "user_chat_id":7,"date":0,"query_id":"q123"}}"#,
    ))
    .expect("event");
    match &ev.event_type {
        EventType::Other(kind) => assert_eq!(kind, "ChatJoinRequest"),
        other => panic!("expected Other, got {other:?}"),
    }
    assert!(ev.data.contains("\"query_id\":\"q123\""));
    assert_eq!(ev.reply_plugin.as_deref(), Some("TGAdapter"));
}

#[test]
fn widget_queries_preserve_the_bot_api_payload() {
    let user = serde_json::json!({"id": 7, "is_bot": false, "first_name": "u"});
    let widget = serde_json::json!({
        "id": "q1", "from": user, "chat_instance": "chat",
        "type": {"type": "data"}, "data": "hello"
    });
    let shared = serde_json::json!({
        "id": "q2", "from": user, "widget_id": "w1",
        "type": {"type": "data"}, "data": "hello"
    });

    for (field, kind, payload) in [
        ("widget_query", "WidgetQuery", widget),
        ("shared_widget_query", "SharedWidgetQuery", shared),
    ] {
        let update = serde_json::json!({"update_id": 1, (field): payload});
        let event = convert_update(&serde_json::from_value(update).unwrap()).unwrap();
        assert_eq!(event.event_type, EventType::Other(kind.to_string()));
        assert_eq!(event.reply_plugin.as_deref(), Some("TGAdapter"));
        let data: serde_json::Value = serde_json::from_str(&event.data).unwrap();
        assert_eq!(data[field], payload);
    }
}

#[test]
fn inline_callback_without_message_is_forwarded() {
    let event = convert_update(&update(
        r#"{"update_id":1,"callback_query":{
            "id":"q1","from":{"id":7,"is_bot":false,"first_name":"u"},
            "chat_instance":"chat","inline_message_id":"inline","data":"click"}}"#,
    ))
    .expect("event");
    assert_eq!(event.event_type, EventType::Other("CallbackQuery".to_string()));
    let data: serde_json::Value = serde_json::from_str(&event.data).unwrap();
    assert_eq!(data["callback_query"]["inline_message_id"], "inline");
}

#[test]
fn widget_and_inviter_are_preserved_as_message_content() {
    for (field, payload) in [
        ("widget", serde_json::json!({"html": "<p>Hello</p>"})),
        (
            "write_access_allowed",
            serde_json::json!({"inviter": {"id": 7, "is_bot": false, "first_name": "u"}}),
        ),
    ] {
        let update = serde_json::json!({"update_id": 1, "message": {
            "message_id": 1, "date": 0, "chat": {"id": 5, "type": "private"}, (field): payload
        }});
        let event = convert_update(&serde_json::from_value(update).unwrap()).unwrap();
        let content = event.message.unwrap().content;
        let [ContentItem::Other { kind, data }] = content.as_slice() else {
            panic!("expected one Telegram-specific content item");
        };
        assert_eq!(kind, field);
        assert_eq!(serde_json::from_str::<serde_json::Value>(data).unwrap(), payload);
    }
}

#[test]
fn rich_message_yields_other_content_item() {
    // A 10.1 rich message can have neither text nor caption; ensure the event
    // still carries content instead of being empty.
    let ev = convert_update(&update(
        r#"{"update_id":1,"message":{
            "message_id":1,"date":0,
            "chat":{"id":5,"type":"private"},
            "rich_message":{"blocks":[{"type":"expandable_blockquote","blocks":[{"type":"divider"}]}]}}}"#,
    ))
    .expect("event");
    let content = ev.message.expect("message").content;
    let [ContentItem::Other { kind, data }] = content.as_slice() else {
        panic!("expected a rich message content item");
    };
    assert_eq!(kind, "rich_message");
    let data: serde_json::Value = serde_json::from_str(data).unwrap();
    assert_eq!(data["blocks"][0]["blocks"][0]["type"], "divider");
}

#[test]
fn largest_photo_size_wins() {
    let ev = convert_update(&update(
        r#"{"update_id":1,"message":{
            "message_id":1,"date":0,
            "chat":{"id":5,"type":"private"},
            "photo":[
                {"file_id":"small","file_unique_id":"s","width":90,"height":90},
                {"file_id":"big","file_unique_id":"b","width":800,"height":600}]}}"#,
    ))
    .expect("event");
    let content = ev.message.expect("message").content;
    assert!(content.iter().any(|c| matches!(c, ContentItem::Image { file_id: Some(id), .. } if id == "big")));
}

#[test]
fn text_mention_reads_sibling_user_field() {
    // TextMention's user is a sibling field on the entity (not embedded in the
    // kind like teloxide); it must land in `at` as the user id.
    let ev = convert_update(&update(
        r#"{"update_id":1,"message":{
            "message_id":1,"date":0,
            "chat":{"id":5,"type":"private"},
            "text":"你好 Alice",
            "entities":[{"type":"text_mention","offset":3,"length":5,
                "user":{"id":99,"is_bot":false,"first_name":"Alice"}}]}}"#,
    ))
    .expect("event");
    assert_eq!(ev.message.expect("message").at, vec!["99"]);
}

#[test]
fn malformed_entity_offset_is_ignored_not_panicking() {
    // Adversarial offsets past the end (or splitting a surrogate) must be
    // skipped: no command extracted, event still a plain Message.
    let ev = convert_update(&update(
        r#"{"update_id":1,"message":{
            "message_id":1,"date":0,
            "chat":{"id":5,"type":"private"},
            "text":"hi",
            "entities":[{"type":"bot_command","offset":50,"length":4}]}}"#,
    ))
    .expect("event");
    assert!(matches!(ev.event_type, EventType::Message));
    assert!(ev.command.is_none());
}

#[test]
fn edited_message_with_command_is_passthrough_not_command() {
    // setChatMemberTag re-delivers history as edited_message updates; a command
    // in an edited message must NOT re-fire — it downgrades to Other passthrough.
    let ev = convert_update(&update(
        r#"{"update_id":1,"edited_message":{
            "message_id":1,"date":0,"edit_date":1,
            "chat":{"id":5,"type":"private"},
            "from":{"id":7,"is_bot":false,"first_name":"u"},
            "text":"/dump http://x",
            "entities":[{"type":"bot_command","offset":0,"length":5}]}}"#,
    ))
    .expect("event");
    match &ev.event_type {
        EventType::Other(kind) => assert_eq!(kind, "EditedMessage"),
        other => panic!("expected Other(EditedMessage), got {other:?}"),
    }
    assert!(ev.command.is_none(), "edited message must not carry a command");
    // Structured message is preserved for opt-in observers.
    assert!(ev.message.is_some(), "edited message payload should be preserved");
    assert_eq!(ev.data, "EditedMessage");
}

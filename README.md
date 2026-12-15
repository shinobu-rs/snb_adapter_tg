A telegram adapter for shinobu

Built on frankenstein 0.54 with long polling for Telegram Bot API 10.5.

Widget queries arrive as `Other("WidgetQuery")` or `Other("SharedWidgetQuery")`.
The event data contains the Bot API payload under `widget_query` or
`shared_widget_query`. Messages with a widget carry a `widget` content item
with the widget JSON.

## Action channel

Other plugins can call whitelisted Telegram methods through the adapter without
any core ABI surface: emit an event with `event_type = Other("tg:<method>")`,
`target_plugin = "TGAdapter"`, and `data` = the Bot API parameters as JSON
(exact Bot API field names). Supported methods: `answer_chat_join_request_query`,
`send_chat_join_request_web_app`, `approve_chat_join_request`,
`decline_chat_join_request`, `restrict_chat_member`, `ban_chat_member`,
`unban_chat_member`, `answer_callback_query`, `get_chat`, `get_me`,
`set_my_settings`, `send_widget`, `send_shared_widget`, `answer_widget_query`,
`edit_message_widget_data`, and `edit_shared_widget_data`.
`get_me` takes no parameters and returns a `BotFullInfo` result.
If `reply_plugin` is set, the adapter answers with `Other("tg:response")`
(`data = {"method", "ok", "result"|"error"}`).

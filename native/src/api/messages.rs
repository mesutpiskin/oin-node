//! Text-only Anthropic Messages wire adapter for the local inference engine.
use super::{generate, App, Chat};
use crate::backend::Message;
use axum::{
    extract::{rejection::JsonRejection, State},
    http::{HeaderMap, StatusCode},
    response::{sse::Event, IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Input {
    model: String,
    max_tokens: u32,
    messages: Vec<Turn>,
    system: Option<Content>,
    temperature: Option<f32>,
    top_p: Option<f32>,
    top_k: Option<u32>,
    stop_sequences: Option<Vec<String>>,
    #[serde(default)]
    stream: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Turn {
    role: String,
    content: Content,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Content {
    Text(String),
    Blocks(Vec<Block>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Block {
    #[serde(rename = "type")]
    kind: String,
    text: String,
}

impl Content {
    fn text(self) -> Option<String> {
        match self {
            Self::Text(text) => Some(text),
            Self::Blocks(blocks) => {
                let mut text = String::new();
                for block in blocks {
                    if block.kind != "text" || block.text.trim().is_empty() {
                        return None;
                    }
                    text.push_str(&block.text);
                }
                Some(text)
            }
        }
        .filter(|s| !s.trim().is_empty())
    }
}

impl Input {
    fn into_chat(self) -> Option<Chat> {
        if self.temperature.is_some_and(|v| !(0.0..=1.0).contains(&v))
            || self.messages.first()?.role != "user"
            || self.messages.last()?.role != "user"
        {
            return None;
        }
        let mut messages = vec![];
        if let Some(system) = self.system {
            messages.push(Message {
                role: "system".into(),
                content: system.text()?,
            });
        }
        for turn in self.messages {
            if turn.role != "user" && turn.role != "assistant" {
                return None;
            }
            let content = turn.content.text()?;
            if let Some(last) = messages.last_mut().filter(|m| m.role == turn.role) {
                last.content.push('\n');
                last.content.push_str(&content);
            } else {
                messages.push(Message {
                    role: turn.role,
                    content,
                });
            }
        }
        Some(Chat {
            model: self.model,
            messages,
            stream: self.stream,
            temperature: self.temperature,
            top_p: self.top_p,
            top_k: self.top_k,
            max_tokens: Some(self.max_tokens),
            stop: self.stop_sequences.map(|s| json!(s)),
            ..Default::default()
        })
    }
}

pub(super) async fn handler(
    State(app): State<App>,
    headers: HeaderMap,
    body: Result<Json<Input>, JsonRejection>,
) -> Response {
    let mut versions = headers.get_all("anthropic-version").iter();
    if !versions.next().is_some_and(|v| v == "2023-06-01") || versions.next().is_some() {
        return error(400, "invalid_anthropic_version");
    }
    let Some(chat) = body.ok().and_then(|Json(input)| {
        if input.messages.len() > 256 {
            return None;
        }
        input.into_chat()
    }) else {
        return error(400, "invalid_request");
    };
    generate(app, headers, chat, true).await
}

pub(super) fn error(status: u16, message: &str) -> Response {
    let kind = match status {
        400 => "invalid_request_error",
        401 => "authentication_error",
        404 => "not_found_error",
        429 => "rate_limit_error",
        _ => "api_error",
    };
    (
        StatusCode::from_u16(status).unwrap(),
        Json(json!({"type":"error", "error":{"type":kind,"message":message}})),
    )
        .into_response()
}

fn reason(part: &Value) -> &'static str {
    if part["finishReason"] == "length" {
        "max_tokens"
    } else if part["stopSequence"].is_string() {
        "stop_sequence"
    } else {
        "end_turn"
    }
}

fn usage(part: &Value) -> Value {
    json!({"input_tokens":part["promptTokens"],"output_tokens":part["completionTokens"]})
}

pub(super) fn response(id: &str, model: &str, text: String, part: &Value) -> Response {
    Json(
        json!({"type":"message","id":id,"role":"assistant","model":model,
        "content":[{"type":"text","text":text}],"stop_reason":reason(part),
        "stop_sequence":part["stopSequence"],"usage":usage(part)}),
    )
    .into_response()
}

fn event(data: Value) -> Event {
    Event::default()
        .event(data["type"].as_str().unwrap())
        .data(data.to_string())
}

pub(super) fn start(id: &str, model: &str, part: &Value) -> [Event; 2] {
    [
        event(json!({"type":"message_start","message":{
            "type":"message","id":id,"role":"assistant","model":model,"content":[],
            "stop_reason":null,"stop_sequence":null,
            "usage":{"input_tokens":part["promptTokens"],"output_tokens":0}
        }})),
        event(json!({"type":"content_block_start","index":0,
            "content_block":{"type":"text","text":""}})),
    ]
}

pub(super) fn delta(part: &Value) -> Event {
    event(json!({"type":"content_block_delta","index":0,
        "delta":{"type":"text_delta","text":part["text"]}}))
}

pub(super) fn finish(part: &Value) -> [Event; 3] {
    [
        event(json!({"type":"content_block_stop","index":0})),
        event(json!({"type":"message_delta","delta":{
            "stop_reason":reason(part),"stop_sequence":part["stopSequence"]},
            "usage":usage(part)})),
        event(json!({"type":"message_stop"})),
    ]
}

pub(super) fn failure() -> Event {
    event(json!({"type":"error","error":{"type":"api_error","message":"generation_failed"}}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_system_and_text_blocks() {
        let input: Input = serde_json::from_value(json!({
            "model":"a", "max_tokens":5, "system":[{"type":"text","text":"policy"}],
            "messages":[{"role":"user","content":[{"type":"text","text":"hello "},{"type":"text","text":"world"}]},
                        {"role":"user","content":"another"}]
        })).unwrap();
        let chat = input.into_chat().unwrap();
        assert_eq!(chat.messages.len(), 2);
        assert_eq!(chat.messages[0].role, "system");
        assert_eq!(chat.messages[1].content, "hello world\nanother");
        assert_eq!(chat.max_tokens, Some(5));
    }

    #[test]
    fn rejects_unsupported_inputs() {
        for turn in [
            json!({"role":"system","content":"policy"}),
            json!({"role":"assistant","content":"answer"}),
            json!({"role":"user","content":[]}),
            json!({"role":"user","content":[{"type":"image","text":"bad"}]}),
            json!({"role":"user","content":[{"type":"text","text":" "}]}),
        ] {
            let input: Input = serde_json::from_value(json!({
                "model":"a","max_tokens":1,"messages":[turn]
            }))
            .unwrap();
            assert!(input.into_chat().is_none());
        }
    }
}

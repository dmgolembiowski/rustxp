use chesslib::GameState;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::env;

pub struct ClaudeClient {
    api_key: String,
    http: Client,
    model: String,
}

#[derive(Serialize)]
struct Message {
    role: String,
    content: String,
}

#[derive(Serialize)]
struct SystemMessage {
    #[serde(rename = "type")]
    msg_type: String,
    text: String,
}

#[derive(Serialize)]
struct ApiRequest {
    model: String,
    max_tokens: u32,
    system: Vec<SystemMessage>,
    messages: Vec<Message>,
}

#[derive(Deserialize)]
struct ApiResponse {
    content: Vec<ContentBlock>,
}

#[derive(Deserialize)]
struct ContentBlock {
    text: Option<String>,
}

#[derive(Deserialize)]
struct ApiError {
    error: Option<ApiErrorDetail>,
}

#[derive(Deserialize)]
struct ApiErrorDetail {
    message: Option<String>,
}

impl ClaudeClient {
    pub fn new() -> Option<Self> {
        let api_key = env::var("ANTHROPIC_API_KEY").ok()?;
        if api_key.is_empty() {
            return None;
        }
        Some(ClaudeClient {
            api_key,
            http: Client::new(),
            model: "claude-sonnet-4-20250514".to_string(),
        })
    }

    /// Create a client from an explicitly provided API key (used by the `login` command).
    pub fn from_key(api_key: String) -> Option<Self> {
        if api_key.is_empty() {
            return None;
        }
        Some(ClaudeClient {
            api_key,
            http: Client::new(),
            model: "claude-sonnet-4-20250514".to_string(),
        })
    }

    pub async fn get_move(&self, game: &mut GameState) -> Result<String, String> {
        let color = game.turn;
        let fen = game.board.to_fen(game.turn);
        let legal_moves: Vec<String> = game.legal_moves().iter().map(|m| m.san.clone()).collect();
        let move_history: Vec<String> = game.move_history.iter().map(|m| m.san.clone()).collect();

        let system_prompt = format!(
            "You are playing chess as {}. Given the board position and legal moves, respond with ONLY your chosen move in standard algebraic notation. Nothing else.",
            color
        );

        let user_msg = format!(
            "FEN: {}\nMove history: {}\nLegal moves: {}",
            fen,
            move_history.join(" "),
            legal_moves.join(", ")
        );

        // First attempt
        match self.call_api(&system_prompt, &user_msg).await {
            Ok(response) => {
                let san = response.trim().to_string();
                if game.find_move_by_san(&san).is_some() {
                    return Ok(san);
                }
                // Retry once
                match self.call_api(&system_prompt, &user_msg).await {
                    Ok(response2) => {
                        let san2 = response2.trim().to_string();
                        if game.find_move_by_san(&san2).is_some() {
                            return Ok(san2);
                        }
                        // Fallback: first legal move
                        if let Some(m) = game.legal_moves().first() {
                            Ok(m.san.clone())
                        } else {
                            Err("No legal moves available".to_string())
                        }
                    }
                    Err(e) => {
                        // On API error, fallback to first legal move
                        if let Some(m) = game.legal_moves().first() {
                            Ok(m.san.clone())
                        } else {
                            Err(e)
                        }
                    }
                }
            }
            Err(e) => {
                // On API error, fallback to first legal move
                if let Some(m) = game.legal_moves().first() {
                    Ok(m.san.clone())
                } else {
                    Err(e)
                }
            }
        }
    }

    async fn call_api(&self, system: &str, user_msg: &str) -> Result<String, String> {
        let request = ApiRequest {
            model: self.model.clone(),
            max_tokens: 32,
            system: vec![SystemMessage {
                msg_type: "text".to_string(),
                text: system.to_string(),
            }],
            messages: vec![Message {
                role: "user".to_string(),
                content: user_msg.to_string(),
            }],
        };

        let response = self
            .http
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|e| format!("HTTP error: {}", e))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|e| format!("Failed to read response: {}", e))?;

        if !status.is_success() {
            if let Ok(err) = serde_json::from_str::<ApiError>(&body) {
                if let Some(detail) = err.error {
                    return Err(format!(
                        "API error ({}): {}",
                        status,
                        detail.message.unwrap_or_default()
                    ));
                }
            }
            return Err(format!("API error ({}): {}", status, body));
        }

        let api_response: ApiResponse =
            serde_json::from_str(&body).map_err(|e| format!("Parse error: {}", e))?;

        api_response
            .content
            .first()
            .and_then(|block| block.text.clone())
            .ok_or_else(|| "Empty response from Claude".to_string())
    }
}

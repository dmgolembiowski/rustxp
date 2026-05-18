use chesslib::GameState;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::env;

pub struct OpponentClient {
    api_key: String,
    http: Client,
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

impl OpponentClient {
    pub fn new() -> Option<Self> {
        let api_key = env::var("API_KEY").ok()?;
        if api_key.is_empty() {
            return None;
        } else {
            Some(OpponentClient {
                api_key,
                http: Client::new(),
            })
        }
    }
    pub fn from_key(api_key: String) -> Option<Self> {
        if api_key.is_empty() {
            return None;
        } else {
            Some(OpponentClient {
                api_key,
                http: Client::new(),
            })
        }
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

    async fn call_api(&self, _system: &str, _user_msg: &str) -> Result<String, String> {
        Err("Unimplemented".to_string())
    }
}

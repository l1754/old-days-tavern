//! Optional, fail-closed tie breaker for local inference. No game/session
//! access, arbitrary URLs, credentials, redirects or model-generated actions.
use game_model::{Action, ContentCatalog, PlayerObservation};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub(super) struct Advisor {
    model: String,
    last_turn: Option<u32>,
    unavailable: bool,
}
impl Advisor {
    pub fn configured() -> Option<Self> {
        let model = std::env::var("OLDDAYS_LOCAL_MODEL").ok()?.trim().to_owned();
        if model.is_empty() || model.len() > 128 || model.chars().any(char::is_control) {
            return None;
        }
        Some(Self {
            model,
            last_turn: None,
            unavailable: false,
        })
    }

    pub fn suggest(
        &mut self,
        view: &PlayerObservation,
        catalog: &ContentCatalog,
        options: &[u32],
        cancel: &AtomicBool,
    ) -> Option<u32> {
        if self.unavailable || self.last_turn == Some(view.turn) || cancel.load(Ordering::Acquire) {
            return None;
        }
        let body = prompt(&self.model, view, catalog, options)?;
        self.last_turn = Some(view.turn);
        let result = ask(11434, &body, cancel).and_then(|v| parse_choice(&v, options));
        if result.is_none() {
            self.unavailable = true;
        }
        result
    }
}

fn prompt(
    model: &str,
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    options: &[u32],
) -> Option<Vec<u8>> {
    if options.len() < 2
        || options.len() > 4
        || view.viewer != view.active_player
        || view.phase != game_model::Phase::Playing
    {
        return None;
    }
    let choices = options
        .iter()
        .map(|id| {
            view.legal_actions.iter().find(|a| {
                a.action_id == *id
                    && matches!(
                        a.action,
                        Action::Attack { .. }
                            | Action::UseHeroPower { .. }
                            | Action::PlayCard { .. }
                    )
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let sides:Vec<_>=view.players.iter().map(|p|{
        let board:Vec<_>=p.board.iter().map(|m|json!({"handle":m.handle,"name":m.name,"attack":m.attack,"health":m.health,"taunt":m.taunt,"shield":m.divine_shield,"frozen":m.frozen,"ready":m.can_attack,"stealth":m.stealth})).collect();
        json!({"class":p.class,"health":p.health,"armor":p.armor,"mana":p.mana,"max_mana":p.max_mana,"weapon":p.weapon,"hand_count":p.hand_count,"deck_count":p.deck_count,"secret_count":p.secrets.len(),"board":board})
    }).collect();
    let cards:Vec<_>=view.hand.iter().map(|c|json!({"handle":c.handle,"name":c.name,"cost":c.cost,"effects":catalog.card(&c.card_id).map(|d|&d.effects)})).collect();
    let input = json!({"viewer":view.viewer,"turn":view.turn,"One":sides[0],"Two":sides[1],"your_hand":cards,"choices":choices});
    let data = json!({"model":model,"temperature":0,"stream":false,"max_tokens":32,
        "response_format":{"type":"json_object"},
        "messages":[{"role":"system","content":"从给定候选中选一个动作。优先本回合斩杀、避免下回合被斩杀、保留关键解牌和安排连招。候选按搜索评分降序，无法确定时选第一个。只返回 JSON 对象，唯一字段 action_id 为候选的整数编号。"},
                    {"role":"user","content":input.to_string()}]});
    serde_json::to_vec(&data).ok().filter(|v| v.len() <= 32768)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    action_id: u32,
}

fn parse_choice(response: &Value, options: &[u32]) -> Option<u32> {
    let text = response["choices"][0]["message"]["content"].as_str()?;
    let choice = serde_json::from_str::<Choice>(text).ok()?;
    options
        .contains(&choice.action_id)
        .then_some(choice.action_id)
}

fn ask(port: u16, body: &[u8], cancel: &AtomicBool) -> Option<Value> {
    let end = Instant::now() + Duration::from_millis(1500);
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut socket = TcpStream::connect_timeout(&addr, Duration::from_millis(150)).ok()?;
    socket
        .set_write_timeout(Some(Duration::from_millis(150)))
        .ok()?;
    let header=format!("POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",body.len());
    socket.write_all(header.as_bytes()).ok()?;
    socket.write_all(body).ok()?;
    let mut data = Vec::new();
    let mut buf = [0; 4096];
    while data.len() < 32768 && !cancel.load(Ordering::Acquire) {
        let remaining = end.checked_duration_since(Instant::now())?;
        socket
            .set_read_timeout(Some(remaining.min(Duration::from_millis(100))))
            .ok()?;
        match socket.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => data.extend_from_slice(&buf[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                ) =>
            {
                continue
            }
            Err(_) => return None,
        }
    }
    if data.len() >= 32768 || cancel.load(Ordering::Acquire) {
        return None;
    }
    let (headers, body) = std::str::from_utf8(&data).ok()?.split_once("\r\n\r\n")?;
    if headers.lines().next()?.split_whitespace().nth(1)? != "200" {
        return None;
    }
    serde_json::from_str(body).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_engine::{Game, GameConfig};
    use game_model::{ActionRequest, Class, PlayerId};
    use std::net::TcpListener;

    #[test]
    fn loopback_accepts_only_the_offered_ids() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut buf = [0; 1024];
            let mut data = Vec::new();
            while !data.ends_with(b"{}") {
                let n = socket.read(&mut buf).unwrap();
                assert_ne!(n, 0);
                data.extend_from_slice(&buf[..n]);
            }
            assert!(data.starts_with(b"POST /v1/chat/completions "));
            let body = json!({"choices":[{"message":{"content":"{\"action_id\":7}"}}]}).to_string();
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        });
        let answer = ask(port, b"{}", &AtomicBool::new(false)).unwrap();
        server.join().unwrap();
        assert_eq!(parse_choice(&answer, &[4, 7]), Some(7));
        assert_eq!(parse_choice(&answer, &[4, 8]), None);
        for bad in [
            "7",
            "null",
            "{}",
            "{\"action_id\":7,\"command\":1}",
            "{\"action_id\":-1}",
        ] {
            assert_eq!(
                parse_choice(&json!({"choices":[{"message":{"content":bad}}]}), &[4, 7]),
                None
            );
        }
    }
    #[test]
    fn prompt_uses_only_visible_fields_and_legal_moves() {
        let catalog = std::sync::Arc::new(game_content::classic_classes_v48().unwrap());
        let classes = [Class::Mage; 2];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
        let mut game = Game::new(
            catalog.clone(),
            GameConfig {
                classes,
                decks,
                seed: 178932,
            },
        )
        .unwrap();
        for p in PlayerId::ALL {
            game.apply(
                p,
                ActionRequest {
                    expected_revision: game.revision(),
                    action: Action::Mulligan { cards: vec![] },
                },
            )
            .unwrap();
        }
        for _ in 0..4 {
            game.apply(
                game.active_player(),
                ActionRequest {
                    expected_revision: game.revision(),
                    action: Action::EndTurn,
                },
            )
            .unwrap();
        }
        let view = game.observe(game.active_player());
        let opts: Vec<_> = view
            .legal_actions
            .iter()
            .filter(|a| matches!(a.action, Action::UseHeroPower { .. }))
            .map(|a| a.action_id)
            .take(2)
            .collect();
        let body = prompt("local", &view, &catalog, &opts).unwrap();
        let msg: Value = serde_json::from_slice(&body).unwrap();
        let state: Value =
            serde_json::from_str(msg["messages"][1]["content"].as_str().unwrap()).unwrap();
        for key in ["One", "Two"] {
            assert!(state[key].get("hand").is_none() && state[key].get("secrets").is_none());
        }
        assert_eq!(
            state["your_hand"].as_array().unwrap().len(),
            view.hand.len()
        );
        for key in ["seed", "rng", "deck", "opponent_hand", "history"] {
            assert!(state.get(key).is_none());
        }
        assert!(prompt("local", &view, &catalog, &[opts[0], u32::MAX]).is_none());
        assert!(prompt(
            "local",
            &view,
            &catalog,
            &[
                opts[0],
                view.legal_actions
                    .iter()
                    .find(|a| matches!(a.action, Action::EndTurn))
                    .unwrap()
                    .action_id
            ]
        )
        .is_none());
    }
}

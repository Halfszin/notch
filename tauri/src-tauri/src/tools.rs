// Ferramentas que o Claude do chat pode usar no Orbi: tarefas, notas, foco, música, volume, estado do PC,
// copiados e abrir sites e atalhos. Cada uma chama a mesma ação que o botão da tela chama.
// Servem aos dois caminhos do chat: o Claude Code (como servidor MCP, em /<código>/mcp no servidor dos
// agentes) e a API (tool use).
use serde_json::{json, Value};

/// (nome, descrição, propriedades do JSON Schema, obrigatórias)
fn defs() -> Vec<(&'static str, &'static str, Value, Vec<&'static str>)> {
    vec![
        ("listar_tarefas", "Lista as tarefas do Orbi, numeradas como aparecem no notch (pendentes primeiro), com a hora do lembrete quando houver.", json!({}), vec![]),
        ("criar_tarefa", "Cria uma tarefa no Orbi. Uma hora no texto vira lembrete no notch (ex.: \"ligar pro banco às 15h\", \"pagar conta amanhã 9:30\").",
            json!({ "texto": { "type": "string", "description": "A tarefa, com a hora se tiver" } }), vec!["texto"]),
        ("concluir_tarefa", "Marca como feita a tarefa com esse número (o de listar_tarefas).",
            json!({ "numero": { "type": "integer", "description": "Número da tarefa, começando em 1" } }), vec!["numero"]),
        ("limpar_tarefas_feitas", "Apaga todas as tarefas já feitas.", json!({}), vec![]),
        ("ler_notas", "Lê as notas rápidas do Orbi.", json!({}), vec![]),
        ("escrever_notas", "Escreve nas notas rápidas do Orbi. Por padrão acrescenta uma linha no fim; com substituir=true troca tudo.",
            json!({ "texto": { "type": "string" }, "substituir": { "type": "boolean", "description": "true apaga as notas atuais (só se a pessoa pediu)" } }), vec!["texto"]),
        ("foco", "Timer de foco do Orbi: iniciar (com minutos opcionais), pausar ou zerar. Devolve o tempo que falta.",
            json!({ "acao": { "type": "string", "enum": ["iniciar", "pausar", "zerar", "status"] }, "minutos": { "type": "integer", "description": "Duração ao iniciar, de 1 a 180" } }), vec!["acao"]),
        ("musica", "Controla a música que está tocando no PC (Spotify ou outro player) e diz o que está tocando.",
            json!({ "acao": { "type": "string", "enum": ["tocar", "pausar", "proxima", "anterior", "status"] } }), vec!["acao"]),
        ("volume", "Muda o volume da música (do Spotify, ou o geral sem Spotify), de 0 a 100.",
            json!({ "valor": { "type": "integer", "description": "0 a 100" } }), vec!["valor"]),
        ("estado_do_pc", "Hora, data, bateria, CPU, memória, temperatura, saída de som e clima, como o Orbi mostra.", json!({}), vec![]),
        ("copiados", "Os últimos textos que a pessoa copiou (Ctrl+C), do mais novo ao mais velho.", json!({}), vec![]),
        ("abrir_site", "Abre um site no navegador padrão.",
            json!({ "endereco": { "type": "string", "description": "ex.: youtube.com ou https://exemplo.com/pagina" } }), vec!["endereco"]),
        ("abrir_atalho", "Abre um dos atalhos da página Atalhos do Orbi pelo nome (apps, pastas e sites que a pessoa salvou; também \"Gravar tela\" e \"Print\").",
            json!({ "nome": { "type": "string" } }), vec!["nome"]),
    ]
}

fn schema(props: &Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false })
}

/// Para o Claude Code (MCP: inputSchema).
pub fn mcp_list() -> Value {
    Value::Array(defs().iter().map(|(n, d, p, r)| json!({ "name": n, "description": d, "inputSchema": schema(p, r) })).collect())
}

/// Para a API (input_schema).
pub fn api_list() -> Vec<Value> {
    defs().iter().map(|(n, d, p, r)| json!({ "name": n, "description": d, "input_schema": schema(p, r) })).collect()
}

/// Roda a ferramenta no núcleo (onde ficam as ações do notch) e espera a resposta, de qualquer thread.
pub fn call_anywhere(name: &str, args: &Value) -> Result<String, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let (name, args) = (name.to_string(), args.clone());
    crate::compat::invoke_from_event_loop(move || { let _ = tx.send(call(&name, &args)); })?;
    rx.recv_timeout(std::time::Duration::from_secs(10)).map_err(|_| "O Orbi não respondeu a tempo.".to_string())?
}

fn s(v: Value) -> String { v.as_str().unwrap_or("").to_string() }
fn list(key: &str) -> Vec<Value> { crate::compat::get_value(key).as_array().cloned().unwrap_or_default() }

/// Uma ferramenta (no núcleo).
pub fn call(name: &str, a: &Value) -> Result<String, String> {
    use crate::compat::{fire, get_value as get};
    let arg_str = |k: &str| a.get(k).and_then(|v| v.as_str()).map(str::trim).filter(|t| !t.is_empty()).map(String::from);
    let arg_int = |k: &str| a.get(k).and_then(|v| v.as_i64());
    let n = crate::Notch;
    match name {
        "listar_tarefas" => {
            let rows: Vec<String> = list("notch.tasks").iter().enumerate().map(|(i, t)| {
                let due = s(t["due"].clone());
                format!("{}. [{}] {}{}", i + 1, if t["done"].as_bool() == Some(true) { "feita" } else { "pendente" }, s(t["title"].clone()),
                    if due.is_empty() { String::new() } else { format!(" (lembrete {due})") })
            }).collect();
            Ok(if rows.is_empty() { "Nenhuma tarefa.".into() } else { rows.join("\n") })
        }
        "criar_tarefa" => {
            let text = arg_str("texto").ok_or("Faltou o texto da tarefa.")?;
            fire("notch.add_task", &[json!(text)]);
            let first = list("notch.tasks").first().cloned().unwrap_or_default();
            let due = s(first["due"].clone());
            Ok(format!("Tarefa criada: {}{}", s(first["title"].clone()), if due.is_empty() { String::new() } else { format!(", com lembrete às {due}") }))
        }
        "concluir_tarefa" => {
            let k = arg_int("numero").ok_or("Faltou o número da tarefa.")?;
            let tasks = list("notch.tasks");
            let t = tasks.get((k - 1).max(0) as usize).filter(|_| k >= 1).ok_or(format!("Não existe a tarefa {k}. Use listar_tarefas."))?;
            if t["done"].as_bool() == Some(true) { return Ok(format!("A tarefa {k} já estava feita.")); }
            let title = s(t["title"].clone());
            fire("notch.toggle_task", &[json!(k - 1)]);
            Ok(format!("Feita: {title}"))
        }
        "limpar_tarefas_feitas" => { fire("notch.clear_done", &[]); Ok("Tarefas feitas apagadas.".into()) }
        "ler_notas" => { let t = s(get("notch.notes")); Ok(if t.trim().is_empty() { "As notas estão vazias.".into() } else { t }) }
        "escrever_notas" => {
            let text = arg_str("texto").ok_or("Faltou o texto.")?;
            let old = s(get("notch.notes"));
            let new = if a["substituir"].as_bool() == Some(true) || old.trim().is_empty() { text } else { format!("{}\n{text}", old.trim_end()) };
            n.set_notes(new.clone());
            fire("notch.notes_edited", &[json!(new)]);
            Ok("Notas salvas.".into())
        }
        "foco" => {
            let running = get("notch.focus_running").as_bool() == Some(true);
            match arg_str("acao").as_deref() {
                Some("iniciar") => {
                    if let Some(m) = arg_int("minutos") { fire("notch.focus_preset", &[json!(m.clamp(1, 180))]); }
                    if get("notch.focus_running").as_bool() != Some(true) { fire("notch.focus_toggle", &[]); }
                }
                Some("pausar") => if running { fire("notch.focus_toggle", &[]) },
                Some("zerar") => fire("notch.focus_reset", &[]),
                _ => {}
            }
            let on = get("notch.focus_running").as_bool() == Some(true);
            Ok(format!("Foco {}: {}", if on { "rodando" } else { "parado" }, s(get("notch.focus_text"))))
        }
        "musica" => {
            let playing = get("notch.playing").as_bool() == Some(true);
            match arg_str("acao").as_deref() {
                Some("tocar") if !playing => fire("notch.play_pause", &[]),
                Some("pausar") if playing => fire("notch.play_pause", &[]),
                Some("proxima") => fire("notch.next", &[]),
                Some("anterior") => fire("notch.previous", &[]),
                _ => {}
            }
            let song = s(get("notch.song"));
            if get("notch.has_media").as_bool() != Some(true) && song == "Nada tocando" { return Ok("Nenhum player de música aberto.".into()); }
            Ok(format!("{} — {} ({}). O player recebe o comando em instantes.", song, s(get("notch.artist")), if playing { "tocando" } else { "pausada" }))
        }
        "volume" => {
            let v = (arg_int("valor").ok_or("Faltou o valor.")?.clamp(0, 100) as f32) / 100.0;
            n.set_volume(v);
            fire("notch.volume_changed", &[json!(v)]);
            Ok(format!("Volume em {}%.", (v * 100.0).round()))
        }
        "estado_do_pc" => {
            let mut parts = vec![format!("{} {}", s(get("notch.date_text")), s(get("notch.clock")))];
            if get("notch.has_battery").as_bool() == Some(true) {
                let b = get("notch.battery").as_f64().unwrap_or(0.0);
                parts.push(format!("bateria {:.0}%{}", b * 100.0, if get("notch.charging").as_bool() == Some(true) { " carregando" } else { "" }));
            }
            parts.push(format!("CPU {}", s(get("notch.cpu_text"))));
            parts.push(format!("memória {} ({})", s(get("notch.ram_text")), s(get("notch.ram_detail"))));
            if let Some(t) = get("notch.temp").as_f64().filter(|t| *t >= 0.0) { parts.push(format!("temperatura {t:.0}°C")); }
            parts.push(format!("som em {}", s(get("notch.audio_device"))));
            let w = s(get("notch.weather_text"));
            if !w.is_empty() { parts.push(format!("clima {w}")); }
            Ok(parts.join("; "))
        }
        "copiados" => {
            let clips: Vec<String> = list("notch.clips").into_iter().map(s).collect();
            Ok(if clips.is_empty() { "Nada copiado ainda.".into() } else { clips.iter().enumerate().map(|(i, c)| format!("{}. {c}", i + 1)).collect::<Vec<_>>().join("\n") })
        }
        "abrir_site" => {
            let text = arg_str("endereco").ok_or("Faltou o endereço.")?;
            let (host, url) = crate::features::site(&text).ok_or("Isso não parece um endereço de site.")?;
            crate::winapi::open(&url);
            Ok(format!("Abri {host}."))
        }
        "abrir_atalho" => {
            let want = arg_str("nome").ok_or("Faltou o nome.")?.to_lowercase();
            let items = list("notch.shortcuts");
            let names: Vec<String> = items.iter().map(|i| s(i["name"].clone())).collect();
            // O último item é o botão "Adicionar", não um atalho.
            let usable = names.len().saturating_sub(1);
            let i = (0..usable).find(|&i| names[i].to_lowercase() == want).or_else(|| (0..usable).find(|&i| names[i].to_lowercase().contains(&want)))
                .ok_or(format!("Não achei esse atalho. Os atalhos são: {}.", names[..usable].join(", ")))?;
            fire("notch.open_shortcut", &[json!(i)]);
            Ok(format!("Abri {}.", names[i]))
        }
        _ => Err(format!("Ferramenta desconhecida: {name}")),
    }
}

/// Um pedido MCP (JSON-RPC) do Claude Code. None = notificação (sem resposta).
pub fn mcp(req: &Value) -> Option<Value> {
    let id = req.get("id")?.clone();
    let method = req["method"].as_str().unwrap_or("");
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": req["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "orbi", "version": env!("CARGO_PKG_VERSION") },
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": mcp_list() })),
        "tools/call" => {
            let name = req["params"]["name"].as_str().unwrap_or("");
            let args = req["params"].get("arguments").cloned().unwrap_or(json!({}));
            let (text, is_error) = match call_anywhere(name, &args) { Ok(t) => (t, false), Err(e) => (e, true) };
            Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": is_error }))
        }
        _ => Err(json!({ "code": -32601, "message": format!("método desconhecido: {method}") })),
    };
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err(e) => json!({ "jsonrpc": "2.0", "id": id, "error": e }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listas_das_ferramentas() {
        let api = api_list();
        assert!(api.iter().all(|t| t["input_schema"]["type"] == "object" && t["name"].as_str().unwrap().chars().all(|c| c.is_ascii_lowercase() || c == '_')));
        assert_eq!(mcp_list().as_array().unwrap().len(), api.len());
    }

    #[test]
    fn mcp_responde_initialize_e_ignora_notificacao() {
        let r = mcp(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } })).unwrap();
        assert_eq!(r["result"]["serverInfo"]["name"], "orbi");
        assert!(mcp(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
        let l = mcp(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).unwrap();
        assert!(l["result"]["tools"].as_array().unwrap().iter().any(|t| t["name"] == "criar_tarefa"));
    }
}

# Orbi

Notch para Windows 10/11, no topo ou nas laterais da tela. Fechado, mostra o anel da bateria (ou a temperatura do PC) e a hora. Com o mouse em cima, ele abre com o personagem do Orbi e as páginas:

- **Tocando:** capa, música, progresso, controles, volume do Spotify e letra sincronizada (LRCLIB). O fundo pega a cor da capa.
- **Tarefas:** com lembrete ("ligar pro banco às 15h" avisa no notch).
- **Foco:** timer de 5, 15, 25 ou 50 minutos.
- **Calendário** do mês.
- **Notas rápidas:** salvas sozinhas.
- **Copiados:** os últimos textos do Ctrl+C.
- **Sistema:** CPU, memória, bateria e temperatura.
- **Atalhos:** apps, pastas e sites.
- **Agentes do Claude Code:** sessões, pedidos de permissão (Permitir / Sempre / Negar pelo notch) e limites do plano.

Tem ainda o **chat com o Claude** (pela assinatura do Claude Code ou por uma chave da API), o clima, os avisos de WhatsApp, Discord, Gmail e Outlook lidos das notificações do Windows, o modo jogo e o notch compacto.

## Instalar
Baixe o **[OrbiRustSetup.exe](https://github.com/Halfszin/notch/releases/download/rust-preview/OrbiRustSetup.exe)** (página [rust-preview](https://github.com/Halfszin/notch/releases/tag/rust-preview)) e abra. Ele instala na sua pasta de usuário, sem pedir administrador, e abre o Orbi. Para desinstalar: *Configurações do Windows → Apps*.

- **SmartScreen:** se ele avisar, clique em *Mais informações* → *Executar assim mesmo*.
- **WebView2:** o Orbi precisa do WebView2 Runtime, que já vem no Windows 11 e no Windows 10 atualizado.
- **Atualizações:** o Orbi se atualiza sozinho. Ele procura versão nova ao abrir e a cada 4 horas, e depois é só clicar em *Reiniciar e atualizar* nas configurações.

## Uso
- **Configurações:** abrir o Orbi com ele já rodando mostra as configurações (posição, tamanho, páginas, avisos, clima, chave da API, Claude Code, atualizações). A engrenagem no notch também abre.
- **Navegar:** a rodinha do mouse, as setas e as bolinhas trocam de página.
- **Mover:** segure o fundo do notch aberto e arraste para outra borda.
- **Dados:** tarefas, notas, atalhos e preferências ficam em `%AppData%\Orbi`. Os erros vão para `rust-erro.log`.

## Como é feito
Motor em **Rust** e tela em **HTML/CSS/JS**, no **Tauri 2** (WebView2). Tudo fica em [`tauri/`](tauri):

- `tauri/src-tauri/src/`: o motor (mídia, áudio, bateria, notificações, agentes do Claude Code, atualizador...).
- `tauri/src-tauri/src/compat.rs`: a ponte entre o motor e a tela.
- `tauri/ui/`: a tela do notch (`index.html`, `main.js`, `style.css`), o personagem (`avatar.js`) e as configurações (`settings.*`).

## Como sai uma versão
Todo push no `main` que mexe em `tauri/` roda `.github/workflows/tauri.yml` numa máquina Windows. O workflow:

1. roda os testes e compila;
2. abre o Orbi e passa pelas páginas, agentes, modo jogo, arrastar e compacto, tirando prints (branch `ci-results-tauri`);
3. se tudo passar, gera o instalador (`tauri/src-tauri/installer.iss`) e publica na prévia `rust-preview`.

## Compilar localmente (Windows)
```
cd tauri/src-tauri
cargo build --release
```
O executável fica em `tauri/src-tauri/target/release/orbi.exe`.

## Versão em C#
A versão anterior, em C#/WPF, fica no repositório [Halfszin/Orb](https://github.com/Halfszin/Orb). A cópia dela na raiz deste repositório ainda gera os releases `v*` (`OrbiSetup.exe`) pelo `.github/workflows/build.yml`.

# Especificação de comportamento: gatilho de borda (referência para o port em Rust)

Esta especificação descreve o comportamento que a implementação de referência em Python
(`dualdesk/edge.py` e `dualdesk/hypr.py`) prova com testes. O port em Rust deve
reproduzir cada cenário 1:1: mesma entrada, mesma saída e o mesmo tipo de recusa.
Os testes de origem ficam em `tests/test_edge.py` e `tests/test_hypr.py`.

Escopo: só a detecção. Esta worktree não contém troca de host. O backend Solaar foi
abandonado antes da implementação (decisão de 10/12/2026: Rust com HID++ ChangeHost
nativo); a seção 6 traz apenas os fatos de protocolo levantados.

Convenções:
- "Blocked" é a recusa fail-closed. Em Rust, use um erro tipado; nunca use panic nem um valor padrão.
- Os tempos estão em milissegundos de um relógio monotônico injetado; os testes nunca usam relógio real.
- As coordenadas são lógicas do layout do Hyprland (as mesmas de `j/cursorpos` e `j/monitors`).
- Marcação de prova: **[RED→GREEN]** quer dizer que o teste falhou antes do código existir; **[teste depois]** quer dizer que o teste foi escrito com o código já pronto e nunca se viu RED.

## 1. Fixture sintética (usada em todos os cenários)

Monitores (resposta de `j/monitors`, campos usados):
- `SYN-L`: description "Synthetic Panel SYN0001"; x=0, y=0, 1920x1080, scale 1, transform 0, enabled.
- `SYN-R`: description "Synthetic Panel SYN0002"; x=1920, y=0, 1920x1080, scale 1, transform 0, enabled.

Config base (versão 1):
- profile "split".
- Uma borda: id "linux-right-to-mac", monitor "Synthetic Panel SYN0002", side "right", target "mac", band_px 2, rearm_px 64, dwell_ms 300.
- devices.mouse: serial "5A1E0001", kind "mouse", channels linux 1, mac 2.
- devices.keyboard: serial "5A1E0002", kind "keyboard", channels linux 2, mac 3.

Os serials e canais são sintéticos. Não são valores da mesa real.

## 2. Configuração (`load_config`)

Regras de esquema:
- Chaves de topo exatas: version, profile, edges, devices. Chave extra ou faltando gera Blocked.
- version deve ser o inteiro 1 (bool não conta como inteiro).
- profile aceita "split" ou "full".
- devices exige exatamente mouse e keyboard. Cada um tem exatamente serial, kind e channels.
- serial: 8 dígitos hex maiúsculos. kind deve ser igual à chave.
- channels: exatamente linux e mac, inteiros de 1 a 3, diferentes entre si. Mouse e teclado precisam de serials distintos.
- edges: lista com até 4 itens. Cada item tem id, monitor, side e target obrigatórios; band_px, rearm_px e dwell_ms são opcionais.
- id segue `[a-z0-9-]{1,40}`. monitor é a description exata do Hyprland (1 a 128 caracteres). side é left, right, top ou bottom. target precisa ser "mac".
- Limites: band_px de 1 a 8 (padrão 2); rearm_px de 16 a 400 (padrão 64); dwell_ms de 150 a 2000 (padrão 350). Ids duplicados geram Blocked.

Cenários:
- C1 **[RED→GREEN]**: base com `edges=[]` → edges vazio; `active=false`; motivo "nenhuma borda configurada (padrão)". Padrão: nenhuma borda.
- C2 **[RED→GREEN]**: base com `profile="full"` → `active=false`; o motivo contém "full" (o KVM atual continua dono da troca; o gatilho de borda fica desligado).
- C3 **[RED→GREEN]**: cada mutação abaixo, aplicada sozinha à base, gera Blocked:
  1. mouse.channels = {linux 1, mac 1} (canais iguais);
  2. keyboard.serial = serial do mouse;
  3. mouse.serial = "mouse" (fora do formato);
  4. mouse.channels.mac = true (bool);
  5. mouse.channels.mac = 4 (fora de 1..3);
  6. edges[0].target = "linux";
  7. edges[0].extra = 1 (chave desconhecida);
  8. edges[0].dwell_ms = 20 (abaixo de 150);
  9. devices sem keyboard;
  10. profile = "maybe".
- C-base (implícito em todos): a base é aceita e `active=true` (split com pelo menos 1 borda).

Sem prova: padrões de band, rearm e dwell quando omitidos; limite de 4 bordas; id duplicado; id ou monitor inválidos; side inválido.

## 3. Geometria do layout (`locate_edge`)

Regras:
- Retângulo lógico de cada monitor: largura e altura são trocadas se transform for ímpar, depois divididas pela escala com `round`. O resultado é (x, y, x+w, y+h), com borda final exclusiva.
- O monitor da borda precisa aparecer exatamente 1 vez pela description e estar habilitado.
- Valores de `line`: right usa x1; left usa x0; bottom usa y1; top usa y0. O span (lo, hi) é o intervalo do outro eixo.
- Borda compartilhada: se algum outro monitor habilitado cobre o pixel logo depois da linha e se sobrepõe no span, Blocked ("not on the outer layout boundary"). Só bordas externas valem.
- Validação de cada monitor: inteiros para x, y, width, height e transform (0..7); disabled é bool; name e description são strings; escala finita e maior que 0 (bool rejeitado); width e height maiores que 0. A lista tem de 1 a 16 monitores.

Cenários:
- G1 **[RED→GREEN]**: base → line=3840, span=(0,1080).
- G2 **[RED→GREEN]**: borda right em SYN0001 (encosta em SYN-R) → Blocked com "boundary".
- G3 **[RED→GREEN]**: cada caso gera Blocked: só [SYN-L] (monitor ausente); fixture + cópia de SYN-R com name "SYN-X" e x=4000 (description duplicada); SYN-R com disabled=true.
- G4 **[RED→GREEN]**: SYN-R com scale 1.5 e transform 1 → line=1920+720=2640, span=(0,1280).
- G5 **[teste depois]**: left em SYN0001 → line 0, span (0,1080); top em SYN0001 → line 0, span (0,1920); bottom em SYN0002 → line 1080, span (1920,3840).
- G6 **[teste depois]**: left em SYN0002 e right em SYN0001 (as duas internas) → Blocked.

Sem prova: o fingerprint do layout (ele é calculado, mas nenhum teste o observa); validação de campos de monitor inválidos; lista vazia ou com mais de 16 itens.

## 4. Detector (máquina de estados)

Semântica honesta: o IPC só fornece a posição do cursor, já presa à tela. "Disparo" quer dizer que o cursor veio do interior, entrou na faixa da borda e ficou nela por `dwell_ms`, com amostras contínuas. Isso não mede pressão para fora. Um cursor que já estava parado na borda nunca dispara.

Definições (rect = retângulo lógico do monitor da borda):
- `d` é a distância até o último pixel da borda: right `x1-1-x`; left `x-x0`; bottom `y1-1-y`; top `y-y0`. Se o ponto estiver fora do rect, `d` é nulo.
- in_band vale quando `d` não é nulo e `d < band_px`.
- away vale quando `d` é nulo (inclui outro monitor ou fora do span) ou `d >= rearm_px`.
- gap é o tempo desde a amostra anterior. Parâmetros: max_gap_ms=80 e cooldown_ms=3000 (padrões do construtor).

Estados: wait-interior (inicial), ready, dwelling e latched. A amostra `sample(t, x, y)` retorna "fire" ou nada.
1. Tempo menor que o anterior → Blocked, sem alterar o estado.
2. wait-interior: se away, vai para ready. Nunca dispara.
3. latched: se away e `t - fired_at >= cooldown`, vai para ready. Nunca dispara.
4. Em ready ou dwelling, fora da faixa → ready, e o dwell é zerado.
5. Na faixa, vindo de ready, ou com gap > max_gap, ou na primeira amostra → dwelling, com dwell_since=t.
6. Na faixa, em dwelling, com `t - dwell_since >= dwell_ms` → latched, fired_at=t, retorna "fire".

Cenários (base, borda right de SYN-R, x de borda = 3839, y=500):
- D1 **[RED→GREEN]**: (0, 3000, 500), seguido de (20i, 3839, 500) para i de 1 a 29 → exatamente um "fire", em t=320.
- D2 **[RED→GREEN]**: (20i, 3839, 500) para i de 0 a 199 (cursor parado na borda desde o início) → nenhum disparo.
- D3 **[RED→GREEN]**: começa em (0, 3000, 500). Depois, 5 ciclos com base=1000k: (base+20i, 3839, 500) para i de 1 a 9, e então (base+200, 3830, 500) → nenhum disparo (toques de 180 ms com debounce).
- D4 **[RED→GREEN]**: (0,3000,500), (20,3839,500), (40,3839,500), (400,3839,500) → nenhum disparo (o gap de 360 ms reinicia o dwell em 400). Em seguida, (400+20i, 3839, 500) para i de 1 a 15 → um "fire" em t=700.
- D5 **[RED→GREEN]**: com t avançando 20 por amostra (salvo indicação), (3000) e depois 20× (3839) → um "fire". Depois, 100 amostras alternando 3830 e 3839 → nenhum disparo (não há rearm perto da borda). Depois, (3700) com cooldown ainda não vencido e 20× (3839) → nenhum disparo. Depois, (3700) com passo de 3000 ms e 20× (3839) → um "fire".
- D6 **[RED→GREEN]**: (0,3000,500); (20i, 3839, 1200) para i de 1 a 39 (fora do rect); (900+20i, 1919, 500) para i de 1 a 39 (borda interna, em outro monitor) → nenhum disparo.
- D7 **[RED→GREEN]**: (0,3000,500) retorna nada; (100,3839,500) retorna nada; (50,3839,500) → Blocked.
- D8 **[teste depois]**: left em SYN0001, com interior (900,500) e borda (0,500); top em SYN0001, com interior (900,500) e borda (900,0); bottom em SYN0002, com interior (2500,500) e borda (2500,1079). Todos começam no interior em t=0 e depois amostram a borda em 20i (i de 1 a 29) → um "fire", no índice 15 (t=320).

Sem prova: a reação do chamador ao Blocked de D7 (proposta: zerar para wait-interior e registrar no log); o watchdog de layout (recalcular a geometria a cada N ms e, se o fingerprint mudar, voltar a wait-interior; se `locate_edge` falhar, pausar o disparo). O watchdog foi projetado, mas não foi implementado.

## 5. IPC do Hyprland (`hypr.py`)

Contrato:
- `socket_path(env, uid)`: XDG_RUNTIME_DIR absoluto. HYPRLAND_INSTANCE_SIGNATURE segue `[A-Za-z0-9_]{1,128}`. O caminho é `$XDG_RUNTIME_DIR/hypr/$SIG/.socket.sock` e deve ser um socket (lstat, sem seguir symlink) do uid atual.
- A allowlist de consulta tem só `cursorpos` e `monitors`. Cada consulta abre uma conexão nova, envia `j/<cmd>` e lê até EOF, com timeout (padrão 0,5 s) e limite de 65536 bytes.
- JSON estrito: chave duplicada, NaN ou Infinity e JSON inválido geram Blocked.
- `cursor()`: objeto com exatamente x e y, números finitos e não-bool; aplica floor. `monitors()` precisa ser uma lista.

Cenários:
- H1 **[RED→GREEN]**: um compositor falso responde `{"x": 3839, "y": 500}` e uma lista de monitores → `cursor()` retorna (3839,500) e `monitors()` retorna a lista. `query("dispatch")` e `query("keyword")` geram Blocked sem enviar nada. O servidor registra exatamente ["j/cursorpos", "j/monitors"].
- H2 **[RED→GREEN]**: cada resposta abaixo gera Blocked: `not json`; `{"x":"1","y":2}`; `{"x":1}`; `{"x":1,"y":2,"x":3}`; `{"x":NaN,"y":2}`; resposta vazia; 70000 caracteres "[".
- H3 **[RED→GREEN]**: um servidor que nunca responde, com timeout de 0,2 s → Blocked.
- H4 **[RED→GREEN]**: socket ausente → Blocked; arquivo regular no lugar do socket → Blocked; socket válido → retorna o caminho; uid diferente → Blocked; assinatura "../x", XDG relativo ou assinatura ausente → Blocked.

Sem prova: floor de coordenadas fracionárias; resposta truncada no meio por EOF; o formato real de `j/cursorpos` no Hyprland 0.57.2. Ele não foi consultado ao vivo, por regra (não ler entrada live). O nome do comando está confirmado no help do `hyprctl` e o socket existe (modo 755, dono lomartins). Antes de usar, confirme com uma única leitura consentida.

## 6. Fatos de protocolo para o backend Rust (não testados aqui)

- ChangeHost (HID++ 0x1814): fn0 retorna [count, current], com current baseado em 0; fn1 [host] troca sem resposta. Queda do link ou ausência de resposta não provam chegada.
- O canal 1..3 de Easy-Switch equivale a host 0..2. Atenção: o Solaar 1.1.20 mostra "Host N" com base 0 em HOSTS INFO e a escolha `change-host` com base 1.
- HOSTS INFO (0x1815) informa paired/unpaired e o nome de cada host. No Solaar, uma leitura de nomes (`get_host_names`) pode gravar o hostname local no slot atual (fn 0x40). Um backend nativo não deve repetir esse efeito colateral.
- Saída do Linux (o dispositivo some do receptor) não é chegada ao Mac. A chegada só se confirma no destino; sem essa prova, o registro deve dizer "solicitada; chegada não verificada".
- Layout real observado (somente metadados de `j/monitors`, sem entrada): HDMI-A-1 "AOC 27G2G4 0x00000309" em x=0; DP-3 "AOC 27G2G4 RFCN5XA001251" em x=1920; os dois em 1920x1080, scale 1. A borda direita do DP-3 é externa. Isso não é config: o mapa de bordas depende de confirmação da Luisa.

## 7. Como rodar a referência

- Suíte completa, isolada (bwrap sem rede, sem /dev real e sem HOME): `bash tools/run-offline.sh`
- Só a borda: `bash tools/run-offline.sh tests.test_edge tests.test_hypr`

# DualDesk KVM

[English](../README.md) · [Prévia v0.1.0a1](https://github.com/lomartins/dualdesk-kvm/releases/tag/v0.1.0a1) · [Testes da CLI](https://github.com/lomartins/dualdesk-kvm/actions/workflows/ci.yml) · [MIT](../LICENSE)

**Ensaie como dois monitores externos e os periféricos compartilhados passam entre Linux e macOS.** A CLI em Python planeja e simula as transições. Ela não troca hardware, não mexe na tela interna, não instala serviço em segundo plano nem oferece agente Windows.

<a href="../demo/demo.mp4"><picture><source type="image/webp" srcset="../demo/demo.webp"><img src="../demo/demo-50fps.gif" alt="Animação do DualDesk KVM com selo SIMULATION • NO HARDWARE" width="960"></picture></a>

[Assista à simulação de 14 segundos (MP4, 60 fps)](../demo/demo.mp4) · [Quadro estático](../demo/poster.png) · [Notas da demo](../demo/README.md)

## Perfis

| Perfil | Externo esquerdo | Externo direito | Periféricos no modelo |
|---|---|---|---|
| `all-linux` | Linux | Linux | Teclado e mouse seguem para o Linux após verificar os dois externos |
| `all-mac` | Mac | Mac | Teclado e mouse seguem para o Mac após verificar os dois externos |
| `split` | Linux | Mac | A seleção do perfil mantém os periféricos onde estão |

No `split`, o Easy-Switch simula apenas a mudança dos periféricos: a chegada do teclado pode fazer o mouse acompanhá-lo, sem alterar o vídeo. A tecla não entra ou sai do `split`, nem ativa o Deskflow. Cada periférico tem seu mapa de canais.

## Experimente

Na raiz do projeto, com Python 3.10+ e pipx:

```sh
pipx install .
dualdesk                 # plano dividido; zero I/O físico e zero gravação de estado
dualdesk doctor
dualdesk simulate all-linux
dualdesk simulate all-mac
dualdesk simulate split
dualdesk status
python3 tools/replay.py
```

`simulated-verified` confirma a leitura do modelo; `hardware_confirmed: false` continua correto. `dualdesk apply split` recusa a ação e sai com código 2. `pipx uninstall dualdesk-kvm` remove a CLI e mantém o diário privado.

## Instalar

Hoje: o wheel da prévia em Python (`pipx install ./dualdesk_kvm-0.1.0a1-py3-none-any.whl`) ou build do Rust a partir do código no Linux. O macOS a partir do código está documentado, mas ainda não foi rodado num Mac. Homebrew e `.dmg` estão planejados e **ainda não estão disponíveis**. Detalhes: [Instalar](install.pt-BR.md) · [Build no macOS](build-macos.pt-BR.md).

## Evidências e limites

Os testes locais no Linux cobrem os testes unitários, a instalação e o replay. O [GitHub Actions](https://github.com/lomartins/dualdesk-kvm/actions/workflows/ci.yml) testa a CLI offline em runners Ubuntu e macOS, sem uma mesa física. Os testes dos observadores de leitura usam dados sintéticos. A troca física não está disponível; não há validação de compatibilidade ou latência de hardware.

[Guia de operação e recuperação](operations.md) · [Como reproduzir os testes](../STATUS.md) · [Origens e avisos de terceiros](../ORIGINS.md)

### Uma autoridade, não dois estados concorrentes

Sem `--peer`, cada instalação tem estado local. Escolha um coordenador e consulte o mesmo diário pelos dois clientes com `dualdesk --peer peer.json status`. O atalho de operação é o mesmo em ambos. Para teste local separado, use `--state-dir DIR` antes do comando. O diretório deve ser privado (`0700`); o padrão é `$XDG_STATE_HOME/dualdesk-kvm`, ou `~/.local/state/dualdesk-kvm`. Não sincronize esse diretório pela rede.

SSH é opcional e só se já existir uma rota privada **autorizada**. Não ative acesso remoto para esta avaliação. Use chave dedicada por operador, chave de host verificada fora de banda, `known_hosts` privado e `restrict,command="… rpc"` para cada chave no coordenador. O comando remoto é fixo; os pedidos são JSON de operações enumeradas. Sem shell de usuário controlado pelo cliente, porta nova, senha, autocadastro ou fallback local. A receita completa, com os campos e restrições, está no [guia de operação](operations.md#one-coordinator-over-ssh). Em timeout, consulte o estado; não repita o pedido no escuro.

### Gatilho, compatibilidade e recuperação

- [Mapa de canais](../examples/channels.json): desativado por padrão. Copie para um arquivo privado para ensaiar, ative só nessa cópia e configure **cada dispositivo**. Teclado e mouse podem usar números diferentes para o mesmo host. Não existe inferência de Windows no slot 3. `windows` pode ser reservado explicitamente, mas não há agente nem perfil Windows.
- O hook recebe `kb_arrived` dos contratos Linux/Mac, dentro de envelope de simulação com sessão, sequência, timestamp e janela descartável de 5 s. Sem bind ativo. `want`, mapa incerto, janela vencida, evento repetido, próxima geração e canal desconhecido não movem o mouse. O Mac legado não fornece a prova completa; a origem deve carimbar a **observação nova**, nunca uma fila antiga. Veja [`tools/replay.py`](../tools/replay.py) e o [contrato](operations.md#arrival-hook-off-by-default).
- Linux: observador opcional DDC GET por fingerprint EDID e AUX único, exercitado com fixtures. Mac: inventário externo CoreGraphics somente leitura por identidade composta, exercitado com fixtures; sem detach validado. Ambos exigem consentimento local explícito. Não executamos esses probes em hardware. Nem um GET prova imagem, escrita ou retorno. [Matriz completa](operations.md#capabilities).
- `apply` físico está bloqueado nos três perfis. Não há GUI, bind de tecla, pareamento, agentes Windows, controle por borda ou instalação de Open LogitechFlow/Deskflow.
- `rolled-back`: o modelo retornou ao baseline, mas a troca falhou. `recovery-required`: não há perfil confirmado. Pare; não apague o lock, não repita eventos nem tente desfazer ações em hardware. Preserve o diário e use **outra** pasta privada para um novo ensaio. A simulação não requer recuperação física. Para uma futura janela assistida autorizada, reserve OSD e periférico local em cada máquina; valide imagem, entrada e layouts por identidade nos dois sentidos antes de habilitar qualquer escrita.

Para reproduzir as falhas sem hardware, use diretórios novos e separados: `dualdesk --state-dir "$(mktemp -d)" rehearse-failure lost-ack` exercita a volta verificada após perda de confirmação na segunda tela; `dualdesk --state-dir "$(mktemp -d)" rehearse-failure hotplug` exercita a recusa de compensação após mudança de identidade. Ambas terminam com código 2 por projeto; não tente novamente no mesmo diário.

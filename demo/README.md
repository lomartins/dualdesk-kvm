# DualDesk KVM: demo

[Assistir em MP4](demo.mp4) · [Projeto](../README.md) · [Origem e licenças](../ORIGINS.md)

![DualDesk KVM demo](demo.webp)

**DualDesk KVM** (PT-BR): animação **simulada**, sem hardware (selo "SIMULATION • NO HARDWARE" visível desde o primeiro quadro). Dois computadores, um Linux e um Mac, dividem a mesa com dois monitores externos. Um cartão de **seleção explícita de perfil** muda os monitores: ambos no Linux (`all-linux`), divididos (`split`: Linux à esquerda, Mac à direita), ambos no Mac (`all-mac`), e de volta. No `split`, um evento de teclado Easy-Switch move **só os periféricos** (teclado/mouse): monitores, linhas de vídeo e imagens ficam idênticos. O notebook mantém a tela interna.

> *Concept demo / Animação ilustrativa.* Não representa dispositivos reais, compatibilidade nem desempenho. Windows não é mostrado nem afirmado.

## Sequência (loop de 14 s, 30 fps, sem áudio)

| Tempo | Estado | O que acontece |
|---|---|---|
| 0–2,4 s | `all-linux` | Linux nos dois monitores; periféricos no Linux |
| 2,4–5,5 s | `split` | Cartão "profile selected · simulated" → Linux à esquerda, Mac à direita |
| 5,5–8,0 s | `split` | Evento Easy-Switch: só o vínculo dos periféricos vai para o Mac; vídeo inalterado |
| 8,0–10,9 s | `all-mac` | Cartão de seleção → Mac nos dois monitores |
| 10,9–14 s | `all-linux` | Cartão de seleção → volta ao início (loop contínuo) |

## Roadmap (não implementado, não mostrado)

Um atalho futuro que entregue vídeo + teclado + mouse num único gesto é só um objetivo. Não existe no preview, nem esta animação o retrata.

## Arquivos

- `demo.mp4`: 1920×1080, H.264, 30 fps, 14 s.
- `poster.png`: quadro de 2 s (`all-linux`, com o selo de simulação).
- `demo.webp`: WebP animado leve (720 px, 12 fps) para o README.
- `src/index.html`: fonte HTML original. O script separado GSAP 3.14.2, necessário para executá-la, não acompanha o repositório.
- `fetch-gsap.sh`: obtém e verifica o GSAP (só rede para o registro npm; não envia dados do projeto). Usa só comandos portáteis (sem `base64 -w0`; `sha256sum`, `shasum` ou `openssl`).
- `test-fetch-gsap.sh`: testa o script com ferramentas GNU e com uma **simulação** de BSD (shims; não é uma execução em macOS/BSD real). Precisa de rede.
- `render.sh`: re-renderiza tudo.

## Reproduzir

```bash
./demo/render.sh          # na raiz; requer Node ≥ 22, npm, FFmpeg e Chrome para HyperFrames
cd demo/src && npx --yes hyperframes@0.9.93 preview
```

As formas 2D e a animação são originais. Não há logos, filmagens, capturas de tela ou áudio. O render usa a fonte Inter ([SIL OFL 1.1](https://github.com/rsms/inter/blob/master/LICENSE.txt)) e o [HyperFrames 0.9.93 (Apache-2.0)](https://github.com/heygen-com/hyperframes/blob/v0.9.93/LICENSE). O HTML usa [GSAP 3.14.2 sob os termos do fornecedor](https://gsap.com/standard-license/). O Git não inclui a fonte, o renderer, o GSAP ou seus caches. As imagens e o vídeo contêm só o resultado renderizado; ver [avisos e origem dos ativos](../ORIGINS.md). Verde representa Linux; lilás representa Mac.

# DualDesk KVM: demo

[Assistir em MP4 (60 fps)](demo.mp4) · [Projeto](../README.md) · [Origem e licenças](../ORIGINS.md)

<picture><source type="image/webp" srcset="demo.webp"><img src="demo-50fps.gif" alt="DualDesk KVM demo, SIMULATION • NO HARDWARE" width="960"></picture>

**DualDesk KVM** (PT-BR): animação **simulada**, sem hardware (selo "SIMULATION • NO HARDWARE" visível desde o primeiro quadro). Dois computadores, um Linux e um Mac, dividem a mesa com dois monitores externos. Um cartão de **seleção explícita de perfil** muda os monitores: ambos no Linux (`all-linux`), divididos (`split`: Linux à esquerda, Mac à direita), ambos no Mac (`all-mac`), e de volta. No `split`, um evento de teclado Easy-Switch move **só os periféricos** (teclado/mouse): monitores, linhas de vídeo e imagens ficam idênticos. O notebook mantém a tela interna.

> *Concept demo / Animação ilustrativa.* Não representa dispositivos reais, compatibilidade nem desempenho. Windows não é mostrado nem afirmado.

## Sequência (loop de 14 s, 60 fps, sem áudio)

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

- `demo.mp4`: 1920×1080, H.264, **60 fps** (840 quadros), 14 s. Fonte da verdade; as demais mídias saem dele.
- `poster.png`: quadro de 2 s (`all-linux`, com o selo de simulação). Use como imagem de pré-visualização/og (por exemplo, a imagem social do repositório, que é uma configuração manual do GitHub).
- `demo.webp`: **hero do README**, WebP animado 960×540, 60 fps reais, cerca de 1 MB.
- `demo-50fps.gif`: GIF de 960×540 a **50 fps** (atraso de 2 cs por quadro), cerca de 2,5 MB. É o fallback universal usado no `<img>` do `<picture>`.
- `demo.apng`: APNG 960×540, 60 fps, paleta de 128 cores, cerca de 3 MB. Alternativa testada, **não** referenciada no README (ver abaixo).
- `src/index.html`: fonte HTML original. O script separado GSAP 3.14.2, necessário para executá-la, não acompanha o repositório. O ponto de troca da marca está marcado com `BRAND-SWAP` (hoje o nome é só texto; o logo novo substitui aquele único `div`).
- `fetch-gsap.sh`: obtém e verifica o GSAP (só rede para o registro npm; não envia dados do projeto). Usa só comandos portáteis (sem `base64 -w0`; `sha256sum`, `shasum` ou `openssl`).
- `test-fetch-gsap.sh`: testa o script com ferramentas GNU e com uma **simulação** de BSD (shims; não é uma execução em macOS/BSD real). Precisa de rede.
- `render.sh [FPS]`: re-renderiza tudo (FPS 24, 30 ou 60; padrão 60) e roda `verify.sh`.
- `verify.sh [FPS]`: confere sem renderizar: MP4 (1920×1080, fps exato, 14×FPS quadros, sem áudio), poster, e o ritmo real de WebP/APNG/GIF lido dos próprios arquivos (GIF: todos os atrasos = 20 ms), com limite de 10 MB por arquivo. Precisa de `ffprobe` e `python3`.

## Por que 60 fps e qual formato

GIF guarda o atraso em centésimos de segundo, então 60 fps exatos não existem; 50 fps (2 cs) é o máximo estável nos navegadores. 60 fps reais só em MP4, WebP animado e APNG.

| Formato | Tamanho | Taxa real medida | Decisão |
|---|---|---|---|
| `demo.webp` (qualidade 70) | ~1,0 MB | passos de 16/17 ms nos trechos em movimento = 60,0 fps; 402 quadros (o codificador funde quadros idênticos, duração total 13,999 s) | **escolhido** para o README |
| `demo.apng` (128 cores) | ~3,2 MB (≈ 48 MB em cores plenas) | 840 quadros em 14 s = 60,0 fps | não usado: maior que o WebP e o GitHub serve `.apng` como `application/octet-stream` |
| `demo-50fps.gif` (128 cores) | ~2,6 MB | 700 quadros × 20 ms = 50 fps | fallback do `<picture>` |
| `demo.mp4` | ~1,1 MB | 840 quadros, 60/1 | vídeo completo, linkado |

Teste no GitHub (branch publicada e PR em rascunho, navegador Chrome): o `README.md` renderizado mantém o `<picture>` com `<source type="image/webp">`; o navegador escolheu `demo.webp` (`currentSrc`), servido como `image/webp`, e `ImageDecoder` leu 402 quadros, animado, repetição infinita. Os arquivos GIF (700 quadros, `image/gif`) e APNG (840 quadros, `application/octet-stream`) também baixam e decodificam como animados. Só o Chrome foi testado; Safari e Firefox também suportam WebP animado, mas isso não foi verificado aqui. Navegadores sem WebP caem no GIF.

## Animação determinística

A timeline GSAP é pausada (`paused: true`) e é função pura do tempo: sem `Math.random`, sem `Date.now`, sem ticker. O HyperFrames busca cada quadro por `tl.time(t)`, então 60 fps só subamostra a mesma curva. Verificado no navegador: varredura em ordem aleatória dos 841 instantes `i/60` dá o mesmo estilo computado de varredura sequencial (a única diferença é `transform: none` contra matriz identidade em elementos parados), e salto direto de 0 para t dá o mesmo resultado de percorrer todos os quadros. Dois renders de 60 fps seguidos não são idênticos byte a byte (ruído do x264 multithread, PSNR mínimo 54,7 dB entre quadros), mas não há jitter de animação. Uma pequena proteção foi adicionada: o `fromTo` de `desk()` agora fixa `opacity: 1` também no destino, para que o estado final não dependa de o quadro inicial ter sido renderizado.

## Reproduzir

```bash
./demo/render.sh          # na raiz (60 fps; use "./demo/render.sh 30" para 30 fps); requer Node ≥ 22, npm, FFmpeg e Chrome para HyperFrames
cd demo/src && npx --yes hyperframes@0.9.93 preview
```

As formas 2D e a animação são originais. Não há logos, filmagens, capturas de tela ou áudio. O render usa a fonte Inter ([SIL OFL 1.1](https://github.com/rsms/inter/blob/master/LICENSE.txt)) e o [HyperFrames 0.9.93 (Apache-2.0)](https://github.com/heygen-com/hyperframes/blob/v0.9.93/LICENSE). O HTML usa [GSAP 3.14.2 sob os termos do fornecedor](https://gsap.com/standard-license/). O Git não inclui a fonte, o renderer, o GSAP ou seus caches. As imagens animadas e o vídeo contêm só o resultado renderizado; ver [avisos e origem dos ativos](../ORIGINS.md). Verde representa Linux; lilás representa Mac.

# 🦀 Ray tracer em Rust

Um ray tracer escrito **do zero em Rust**, sem engine gráfica, que roda de dois jeitos:

- **No terminal**: renderiza usando todos os núcleos do processador e salva um PNG.
- **No navegador**: compilado para **WebAssembly** e distribuído entre **Web Workers**, com controles interativos.

**[▶ Abrir a demo no navegador](https://netero-mac.github.io/Ray-Tracer/)**

![Cena aleatória com quase 200 esferas e desfoque de lente](docs/aleatoria.png)

| Cena clássica | Mesma cena com a câmera girada 120° |
|---|---|
| ![Cena clássica](docs/classica.png) | ![Cena clássica girada](docs/classica-angulo.png) |

## Recursos

- **Três materiais:** fosco (Lambertiano), metal com aspereza ajustável e vidro com refração (lei de Snell), reflexão interna total e efeito Fresnel (aproximação de Schlick).
- **Câmera configurável:** posição, alvo, campo de visão e **desfoque de lente** (profundidade de campo).
- **BVH (Bounding Volume Hierarchy):** árvore de caixas envolventes que reduz o custo por raio de O(n) para ~O(log n).
- **Renderização paralela** com [`rayon`](https://crates.io/crates/rayon) no terminal e com Web Workers no navegador.
- **Resultado determinístico:** cada linha tem sua própria semente aleatória, então a imagem sai idêntica byte a byte com 1 ou com 8 threads.
- **WebAssembly sem dependências:** a versão web não usa `wasm-bindgen` nem nenhuma crate. São só funções `extern "C"` e um arquivo `.wasm` de ~54 KB.
- **28 testes** (unitários e de integração) e CI com `rustfmt`, `clippy` e testes. A demo só é publicada no GitHub Pages depois que a CI passa.

## Como rodar

Pré-requisito: [Rust](https://rustup.rs/) instalado.

```bash
cargo run --release
```

Com opções:

```bash
cargo run --release -- --cena aleatoria --largura 1200 --amostras 200 --abertura 0.1 --saida minha-cena.png
```

| Opção | Descrição | Padrão |
|---|---|---|
| `--cena` | `classica` ou `aleatoria` | `classica` |
| `--largura` / `--altura` | tamanho da imagem em pixels | `800` / 16:9 |
| `--amostras` | raios por pixel (mais = menos ruído) | `100` |
| `--profundidade` | quiques máximos por raio | `50` |
| `--angulo` | gira a câmera ao redor da cena (graus) | `0` |
| `--abertura` | desfoque da lente | `0` |
| `--saida` | arquivo PNG de saída | `imagem.png` |

### Versão web

```bash
rustup target add wasm32-unknown-unknown
./build-web.sh
python3 -m http.server 8000 -d web
```

Depois, abra <http://localhost:8000>.

### Testes

```bash
cargo test
```

## Desempenho

Cena aleatória (197 esferas), 800×450 pixels, 100 amostras por pixel, num notebook com 8 threads:

| Versão | Tempo | Ganho |
|---|---:|---:|
| Lista simples, 1 thread | 133 s | 1× |
| Lista simples, 8 threads | 71 s | 1,9× |
| BVH, 1 thread | 50 s | 2,7× |
| **BVH, 8 threads** | **21,5 s** | **6,2×** |

No navegador (WebAssembly com 8 Web Workers), a cena clássica em 640×360 com 30 amostras renderiza em ~1,1 s, cerca de 6 milhões de raios por segundo.

## Arquitetura

```
src/
├── lib.rs        Biblioteca usada pelo terminal e pela web
├── vec3.rs       Vetor 3D: pontos, direções e cores (operadores sobrecarregados)
├── ray.rs        Raio: origem + t · direção
├── random.rs     Gerador aleatório próprio (xorshift), determinístico
├── hittable.rs   Trait Hittable, esfera e lista de objetos
├── bvh.rs        Árvore de caixas envolventes (aceleração)
├── material.rs   Fosco, metal e vidro (enum + match)
├── camera.rs     Câmera com campo de visão e desfoque
├── scene.rs      Cenas prontas
├── render.rs     Cálculo da cor de cada pixel + renderização paralela
├── wasm.rs       Funções exportadas para o JavaScript
└── main.rs       Programa de linha de comando
web/
├── index.html    Interface da demo
├── app.js        Divide a imagem em faixas e distribui entre os workers
└── worker.js     Cada worker roda sua própria instância do WebAssembly
```

Como a imagem é dividida no navegador: o `app.js` compila o `.wasm` uma única vez e envia o módulo para N workers (um por núcleo). Cada worker renderiza faixas intercaladas de 4 linhas e devolve os pixels, que são desenhados no `<canvas>` assim que chegam. Se algum worker falhar, os outros são interrompidos e o erro aparece na tela.

```
.github/workflows/
├── ci.yml        rustfmt, clippy (terminal e wasm), testes e build web
└── pages.yml     Publica a demo, só depois que a CI passa na main
```

## O que eu aprendi

- **Ownership e borrowing na prática:** o `rayon` só compila porque o Rust prova que duas threads nunca escrevem na mesma linha da imagem.
- **Traits e generics:** o renderizador aceita qualquer `Hittable`, seja lista simples ou BVH.
- **Enums com dados:** cada material é uma variante de `enum`, tratada com `match`.
- **Compilação condicional:** `#[cfg(target_arch = "wasm32")]` separa o código de terminal do código web.
- **WebAssembly "na unha":** memória linear, ponteiros e `extern "C"`, sem ferramentas que escondam o funcionamento.

## Próximos passos

- [ ] Pool fixo de Web Workers (hoje a prévia recria todos os workers a cada movimento do controle)
- [ ] Renderização progressiva na web: a imagem vai ficando nítida conforme as amostras se acumulam
- [ ] BVH mais rápida: inverso da direção calculado uma vez por raio, filho mais próximo primeiro, nós num `Vec` plano
- [ ] Novos objetos: planos, triângulos e malhas `.obj`
- [ ] Texturas e luzes (materiais emissivos)
- [ ] Cenas descritas em arquivo (JSON/TOML com `serde`)
- [ ] SIMD para acelerar o cálculo de interseções

## Créditos

Baseado na série de livros gratuitos [Ray Tracing in One Weekend](https://raytracing.github.io/), de Peter Shirley, Trevor David Black e Steve Hollasch.

## Licença

[MIT](LICENSE)

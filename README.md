# 🦀 Ray tracer em Rust

Um ray tracer escrito **do zero em Rust**, sem engine gráfica, que roda de dois jeitos:

- **No terminal**: renderiza usando todos os núcleos do processador e salva um PNG.
- **No navegador**: compilado para **WebAssembly** e distribuído entre **Web Workers**, com controles interativos.

**[▶ Abrir a demo no navegador](https://netero-mac.github.io/Ray-Tracer/)**

![Cena aleatória com quase 200 esferas, chão xadrez e desfoque de lente](docs/aleatoria.png)

| Cena clássica | Mesma cena com a câmera girada 120° | Cornell box |
|---|---|---|
| ![Cena clássica](docs/classica.png) | ![Cena clássica girada](docs/classica-angulo.png) | ![Cornell box iluminada só pela luz do teto](docs/cornell.png) |

## Recursos

- **Quatro materiais:** fosco (Lambertiano), metal com aspereza ajustável, vidro com refração (lei de Snell), reflexão interna total e efeito Fresnel (aproximação de Schlick), e **luz** (material emissivo).
- **Texturas:** cor sólida ou **xadrez 3D**, que funciona em qualquer forma.
- **Formas:** esferas, **retângulos** e caixas, guardados juntos num `enum Objeto`.
- **Três cenas:** a clássica do livro, uma aleatória (a `--semente` sorteia outra) e a **Cornell box**, uma sala fechada com fundo preto, iluminada só por uma luz no teto.
- **Câmera configurável:** posição, alvo, campo de visão e **desfoque de lente** (profundidade de campo).
- **BVH (Bounding Volume Hierarchy):** árvore de caixas envolventes que reduz o custo por raio de O(n) para ~O(log n). Os nós ficam num `Vec` contínuo, o percurso usa uma pilha e visita primeiro o filho mais próximo.
- **Roleta russa:** raios que já perderam quase toda a energia param mais cedo, sem mudar a cor média (há um teste que confere isso).
- **Renderização paralela** com [`rayon`](https://crates.io/crates/rayon) no terminal e com Web Workers no navegador.
- **Renderização progressiva na web:** a imagem aparece granulada quase na hora e fica nítida a cada passada (1, 1, 2, 4, 8... amostras por pixel). Mexer na câmera cancela o trabalho antigo na hora.
- **Resultado determinístico:** cada linha tem sua própria semente aleatória, então a imagem sai idêntica byte a byte com 1 ou com 8 threads, e também entre o terminal e a web.
- **WebAssembly sem dependências:** a versão web não usa `wasm-bindgen` nem nenhuma crate. São só funções `extern "C"` e um arquivo `.wasm` de ~57 KB.
- **47 testes** (unitários e de integração), incluindo um **teste de regressão visual**: cada cena é renderizada pequena e comparada com um hash guardado. A CI roda `rustfmt`, `clippy` e os testes, e a demo só é publicada no GitHub Pages depois que a CI passa.

## Como rodar

Pré-requisito: [Rust](https://rustup.rs/) instalado.

```bash
cargo run --release
```

Com opções:

```bash
cargo run --release -- --cena aleatoria --largura 1200 --amostras 200 --saida minha-cena.png
cargo run --release -- --cena cornell --largura 600 --amostras 1000 --saida cornell.png
```

| Opção | Descrição | Padrão |
|---|---|---|
| `--cena` | `classica`, `aleatoria` ou `cornell` | `classica` |
| `--largura` / `--altura` | tamanho da imagem em pixels (máx. 16384 por lado) | `800` / 16:9 (quadrada na `cornell`) |
| `--amostras` | raios por pixel (mais = menos ruído) | `100` |
| `--profundidade` | quiques máximos por raio | `50` |
| `--angulo` | gira a câmera ao redor da cena (graus) | `0` |
| `--abertura` | desfoque da lente | `0.1` na `aleatoria`, `0` nas outras |
| `--semente` | sorteia outra cena aleatória | `2026` |
| `--saida` | arquivo PNG de saída | `imagem.png` |

A Cornell box precisa de bem mais amostras que as outras cenas: como a única luz é a do teto, só os raios que a acertam por sorte trazem luz, e com poucas amostras a imagem fica granulada.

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

Se você mudar a imagem de alguma cena de propósito, o teste `imagens_de_referencia_nao_mudaram` vai falhar e mostrar o hash novo. Confira a imagem e troque o valor em `tests/render.rs`.

## Desempenho

Primeira versão: cena aleatória (197 esferas), 800×450 pixels, 100 amostras por pixel, num notebook com 8 threads:

| Versão | Tempo | Ganho |
|---|---:|---:|
| Lista simples, 1 thread | 133 s | 1× |
| Lista simples, 8 threads | 71 s | 1,9× |
| BVH, 1 thread | 50 s | 2,7× |
| **BVH, 8 threads** | **21,5 s** | **6,2×** |

Depois disso, a BVH foi reescrita (nós num `Vec` plano, inverso da direção calculado uma vez por raio, filho mais próximo primeiro, divisão no ponto médio espacial) e ganhou a roleta russa. Juntas, essas mudanças deixaram o renderizador **~1,5× mais rápido** nas cenas clássica e aleatória. A medição foi feita alternando as duas versões várias vezes, com 1 thread, comparando o tempo de CPU.

Duas ideias foram testadas e descartadas:
- **`f32` em vez de `f64`:** ficou 26% mais lento na cena aleatória. O chão é uma esfera de raio 1000, e a interseção perde precisão nessa escala.
- **Folhas da BVH com 1 ou 4 objetos:** 2 por folha foi o melhor.

No navegador (WebAssembly com 8 Web Workers), a primeira versão renderizava a cena clássica em 640×360 com 30 amostras em ~1,1 s, cerca de 6 milhões de raios por segundo.

## Arquitetura

```
src/
├── lib.rs        Biblioteca usada pelo terminal e pela web
├── vec3.rs       Vetor 3D: pontos, direções e cores (operadores sobrecarregados)
├── ray.rs        Raio: origem + t · direção
├── random.rs     Gerador aleatório próprio (xorshift), determinístico
├── hittable.rs   Trait Hittable, esfera, enum Objeto e lista de objetos
├── quad.rs       Retângulos (paralelogramos) e caixas
├── bvh.rs        Árvore de caixas envolventes (aceleração)
├── material.rs   Fosco, metal, vidro e luz (enum + match)
├── texture.rs    Texturas: cor sólida e xadrez
├── camera.rs     Câmera com campo de visão e desfoque
├── scene.rs      Cenas prontas (clássica, aleatória, Cornell box)
├── render.rs     Cor de cada pixel, fundo, roleta russa, renderização paralela
├── wasm.rs       Funções exportadas para o JavaScript
└── main.rs       Programa de linha de comando
web/
├── index.html    Interface da demo
├── app.js        Pool de workers, controles e desenho no <canvas>
└── worker.js     Renderiza as faixas dele em passadas, com a própria instância do WebAssembly
```

Como a imagem é dividida no navegador:

1. O `app.js` compila o `.wasm` uma única vez e cria um **pool fixo** de N workers (um por núcleo), que é reaproveitado entre as renderizações.
2. Cada worker cuida de faixas intercaladas de 4 linhas e só reserva memória para as linhas dele.
3. O trabalho é feito em **passadas**: a cada passada, o worker soma mais amostras a cada pixel e devolve a faixa com a média até ali, que é desenhada no `<canvas>` na hora.
4. Entre uma faixa e outra, o worker para por um instante para ler mensagens. Se chegou um pedido novo (o usuário mexeu na câmera), ele abandona o antigo. Enquanto o controle é arrastado, a página pede no máximo uma renderização por quadro da tela.
5. Se algum worker falhar, todos são interrompidos e o erro aparece na tela. O pool é recriado no próximo pedido.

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

- [x] Pool fixo de Web Workers
- [x] Renderização progressiva na web
- [x] BVH mais rápida: nós num `Vec` plano, inverso da direção calculado uma vez por raio, filho mais próximo primeiro
- [x] Retângulos e caixas
- [x] Texturas (xadrez) e luzes (materiais emissivos)
- [ ] **Amostragem direta das luzes**, para a Cornell box ficar nítida com bem menos amostras
- [ ] Triângulos e malhas `.obj`
- [ ] Rotação e translação de objetos (caixas giradas, como no livro)
- [ ] Cenas descritas em arquivo (JSON/TOML com `serde`, só na versão de terminal)
- [ ] SIMD para acelerar o cálculo de interseções
- [ ] Passar o `.wasm` pelo `wasm-opt` no build

## Créditos

Baseado na série de livros gratuitos [Ray Tracing in One Weekend](https://raytracing.github.io/), de Peter Shirley, Trevor David Black e Steve Hollasch.

## Licença

[MIT](LICENSE)

//! Ponte entre o Rust e o JavaScript (versão web).
//!
//! Não usamos `wasm-bindgen`: exportamos funções simples com `extern "C"`,
//! que recebem e devolvem só números. O JavaScript lê os pixels direto da
//! memória do WebAssembly usando o ponteiro devolvido por `preparar`.
//!
//! Cada Web Worker do navegador carrega sua própria cópia deste módulo, então
//! cada um tem seu próprio `ESTADO`.

use std::sync::Mutex;

use crate::render::{render_linha, RenderConfig};
use crate::scene::{construir, Cena, CenaId, OpcoesCena};

struct Estado {
    cena: Cena,
    cfg: RenderConfig,
    /// Imagem inteira em RGBA (4 bytes por pixel), como o `<canvas>` espera.
    pixels: Vec<u8>,
}

static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);

/// Monta a cena e reserva a memória da imagem.
/// Devolve o endereço (na memória do WebAssembly) onde os pixels ficam.
#[no_mangle]
pub extern "C" fn preparar(
    cena: u32,
    largura: u32,
    altura: u32,
    amostras: u32,
    profundidade: u32,
    angulo: f64,
    abertura: f64,
) -> *const u8 {
    let largura = largura.max(1);
    let altura = altura.max(1);
    let opcoes = OpcoesCena {
        proporcao: largura as f64 / altura as f64,
        angulo,
        abertura: abertura.max(0.0),
    };
    let id = CenaId::from_indice(cena).unwrap_or(CenaId::Classica);

    let estado = Estado {
        cena: construir(id, &opcoes),
        cfg: RenderConfig {
            largura,
            altura,
            amostras: amostras.max(1),
            profundidade: profundidade.max(1),
        },
        pixels: vec![0; largura as usize * altura as usize * 4],
    };
    // Mover o Vec para dentro do Estado não muda onde os dados estão na memória.
    let ponteiro = estado.pixels.as_ptr();
    *ESTADO.lock().unwrap() = Some(estado);
    ponteiro
}

/// Renderiza `quantidade` linhas a partir da linha `inicio` (0 = topo).
#[no_mangle]
pub extern "C" fn renderizar_linhas(inicio: u32, quantidade: u32) {
    let mut guarda = ESTADO.lock().unwrap();
    let Some(Estado { cena, cfg, pixels }) = guarda.as_mut() else {
        return; // `preparar` ainda não foi chamado
    };

    let largura_linha = cfg.largura as usize * 4;
    let fim = inicio.saturating_add(quantidade).min(cfg.altura);
    for j in inicio..fim {
        let comeco = j as usize * largura_linha;
        let linha = &mut pixels[comeco..comeco + largura_linha];
        render_linha(&cena.mundo, &cena.camera, cfg, j, linha, 4);
    }
}

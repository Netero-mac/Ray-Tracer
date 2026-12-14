//! Ponte entre o Rust e o JavaScript (versão web).
//!
//! Não usamos `wasm-bindgen`: exportamos funções simples com `extern "C"`,
//! que recebem e devolvem só números. O JavaScript lê os pixels direto da
//! memória do WebAssembly usando o ponteiro devolvido por `renderizar_faixa`.
//!
//! Cada Web Worker do navegador carrega sua própria cópia deste módulo, então
//! cada um tem seu próprio `ESTADO`. Um worker só cuida de algumas linhas da
//! imagem (as "faixas" dele), então só guarda a memória dessas linhas.

use std::sync::Mutex;

use crate::render::{acumular_linha, escrever_linha, semente, Formato, RenderConfig};
use crate::scene::{construir, Cena, CenaId, OpcoesCena};
use crate::vec3::Color;

struct Estado {
    cena: Cena,
    cfg: RenderConfig,
    /// Soma das amostras de cada pixel das linhas deste worker
    /// (`linhas_locais × largura`), acumulada passada após passada.
    soma: Vec<Color>,
    /// Quantas amostras cada linha local já recebeu.
    amostras_por_linha: Vec<u32>,
    /// Bytes RGBA de uma faixa, prontos para o `<canvas>`.
    saida: Vec<u8>,
}

static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);

/// Desfoque de lente sugerido para a cena (o mesmo que a linha de comando usa).
#[no_mangle]
pub extern "C" fn abertura_padrao(cena: u32) -> f64 {
    CenaId::from_indice(cena).map_or(0.0, CenaId::abertura_padrao)
}

/// Proporção (largura / altura) sugerida para a cena: a Cornell box é quadrada.
#[no_mangle]
pub extern "C" fn proporcao_padrao(cena: u32) -> f64 {
    CenaId::from_indice(cena).map_or(16.0 / 9.0, CenaId::proporcao_padrao)
}

/// Monta a cena e reserva a memória de `linhas_locais` linhas e de uma faixa
/// de até `lote` linhas.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn preparar(
    cena: u32,
    largura: u32,
    altura: u32,
    profundidade: u32,
    angulo: f64,
    abertura: f64,
    semente_cena: u32,
    linhas_locais: u32,
    lote: u32,
) {
    let largura = largura.max(1);
    let altura = altura.max(1);
    let opcoes = OpcoesCena {
        proporcao: largura as f64 / altura as f64,
        angulo,
        abertura: abertura.max(0.0),
        semente: semente_cena as u64,
    };
    let id = CenaId::from_indice(cena).unwrap_or(CenaId::Classica);
    let largura_us = largura as usize;

    *ESTADO.lock().unwrap() = Some(Estado {
        cena: construir(id, &opcoes),
        cfg: RenderConfig {
            largura,
            altura,
            amostras: 0, // não usado: cada passada diz quantas amostras tirar
            profundidade: profundidade.max(1),
        },
        soma: vec![Color::zero(); linhas_locais as usize * largura_us],
        amostras_por_linha: vec![0; linhas_locais as usize],
        saida: vec![0; lote.max(1) as usize * largura_us * 4],
    });
}

/// Soma `amostras` amostras em `quantidade` linhas a partir da linha `inicio`
/// da imagem (0 = topo), guardadas a partir da linha local `local`.
///
/// Devolve o endereço dos bytes RGBA da faixa, já com a média de todas as
/// amostras acumuladas até agora (ou 0 se `preparar` não foi chamado).
#[no_mangle]
pub extern "C" fn renderizar_faixa(
    inicio: u32,
    local: u32,
    quantidade: u32,
    amostras: u32,
    passada: u32,
) -> *const u8 {
    let mut guarda = ESTADO.lock().unwrap();
    let Some(estado) = guarda.as_mut() else {
        return std::ptr::null();
    };
    let Estado {
        cena,
        cfg,
        soma,
        amostras_por_linha,
        saida,
    } = estado;

    let largura = cfg.largura as usize;
    let linhas_locais = amostras_por_linha.len() as u32;
    let lote = (saida.len() / (largura * 4)) as u32;
    // Protege contra índices fora do lugar vindos do JavaScript.
    let quantidade = quantidade
        .min(cfg.altura.saturating_sub(inicio))
        .min(linhas_locais.saturating_sub(local))
        .min(lote);

    for k in 0..quantidade {
        let j = inicio + k;
        let l = (local + k) as usize;
        let soma_linha = &mut soma[l * largura..(l + 1) * largura];
        acumular_linha(cena, cfg, j, amostras, semente(j, passada), soma_linha);
        amostras_por_linha[l] += amostras;

        let saida_linha = &mut saida[k as usize * largura * 4..(k as usize + 1) * largura * 4];
        escrever_linha(
            soma_linha,
            amostras_por_linha[l].max(1),
            saida_linha,
            Formato::Rgba,
        );
    }
    saida.as_ptr()
}

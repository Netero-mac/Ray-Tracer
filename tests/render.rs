//! Testes de integração: usam a biblioteca "de fora", como o programa principal usa.

use std::sync::atomic::{AtomicU32, Ordering};

use raytracer::render::{render, RenderConfig};
use raytracer::scene::{construir, CenaId, OpcoesCena};

fn config_pequena() -> RenderConfig {
    RenderConfig {
        largura: 48,
        altura: 27,
        amostras: 4,
        profundidade: 10,
    }
}

#[test]
fn imagem_tem_o_tamanho_certo_e_nao_e_toda_preta() {
    for id in CenaId::TODAS {
        let cfg = config_pequena();
        let cena = construir(id, &OpcoesCena::default());
        let pixels = render(&cena, &cfg, || {});

        assert_eq!(pixels.len(), (cfg.largura * cfg.altura * 3) as usize);
        let media = pixels.iter().map(|&b| b as f64).sum::<f64>() / pixels.len() as f64;
        // A Cornell box só tem uma luz e fundo preto: é bem mais escura que as
        // cenas com céu, mas ainda assim não pode ficar toda preta.
        let minimo = if id == CenaId::Cornell { 15.0 } else { 30.0 };
        assert!(
            media > minimo,
            "cena {} escura demais: média {media}",
            id.nome()
        );
    }
}

#[test]
fn renderizar_duas_vezes_da_a_mesma_imagem() {
    // Como cada linha tem sua própria semente, a ordem das threads não importa.
    let cfg = config_pequena();
    let opcoes = OpcoesCena {
        abertura: 0.1,
        angulo: 30.0,
        ..OpcoesCena::default()
    };
    let cena = construir(CenaId::Aleatoria, &opcoes);
    let a = render(&cena, &cfg, || {});
    let b = render(&cena, &cfg, || {});
    assert_eq!(a, b);
}

#[test]
fn progresso_e_chamado_uma_vez_por_linha() {
    let cfg = config_pequena();
    let cena = construir(CenaId::Classica, &OpcoesCena::default());
    let chamadas = AtomicU32::new(0);
    render(&cena, &cfg, || {
        chamadas.fetch_add(1, Ordering::Relaxed);
    });
    assert_eq!(chamadas.into_inner(), cfg.altura);
}

/// Hash FNV-1a de 64 bits: simples, rápido e sem dependências.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &b| {
        (hash ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Teste de regressão visual: cada cena, renderizada pequena, precisa dar
/// exatamente os mesmos bytes de sempre. Se você mudou a imagem *de propósito*
/// (nova cena, novo material, correção de bug), confira o resultado e troque o
/// hash pelo valor mostrado na falha.
///
/// Observação: funções como `tan` e `sin` podem diferir no último bit entre
/// sistemas operacionais. Os valores abaixo valem para o Linux da CI.
#[test]
fn imagens_de_referencia_nao_mudaram() {
    let cfg = config_pequena();
    let mut diferentes = Vec::new();
    for (id, esperado) in REFERENCIAS {
        let cena = construir(id, &OpcoesCena::default());
        let hash = fnv1a(&render(&cena, &cfg, || {}));
        if hash != esperado {
            diferentes.push(format!(
                "{}: esperado {esperado:#018x}, obtido {hash:#018x}",
                id.nome()
            ));
        }
    }
    assert!(
        diferentes.is_empty(),
        "a imagem mudou:\n{}",
        diferentes.join("\n")
    );
}

const REFERENCIAS: [(CenaId, u64); 3] = [
    (CenaId::Classica, 0x01725ce394a0a2f2),
    (CenaId::Aleatoria, 0x9b6701296e0b3ff5),
    (CenaId::Cornell, 0x9940384b4dc81777),
];

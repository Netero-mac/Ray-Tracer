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
        let pixels = render(&cena.mundo, &cena.camera, &cfg, || {});

        assert_eq!(pixels.len(), (cfg.largura * cfg.altura * 3) as usize);
        let media = pixels.iter().map(|&b| b as f64).sum::<f64>() / pixels.len() as f64;
        assert!(
            media > 30.0,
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
    let a = render(&cena.mundo, &cena.camera, &cfg, || {});
    let b = render(&cena.mundo, &cena.camera, &cfg, || {});
    assert_eq!(a, b);
}

#[test]
fn progresso_e_chamado_uma_vez_por_linha() {
    let cfg = config_pequena();
    let cena = construir(CenaId::Classica, &OpcoesCena::default());
    let chamadas = AtomicU32::new(0);
    render(&cena.mundo, &cena.camera, &cfg, || {
        chamadas.fetch_add(1, Ordering::Relaxed);
    });
    assert_eq!(chamadas.into_inner(), cfg.altura);
}

//! Câmera configurável: posição, para onde olha, ângulo de visão e desfoque.
//!
//! Imagine uma "janela" retangular na frente da câmera; para cada pixel,
//! disparamos um raio da câmera passando por aquele ponto da janela.

use crate::random::Rng;
use crate::ray::Ray;
use crate::vec3::{Point3, Vec3};

/// Parâmetros "humanos" da câmera. A partir deles calculamos a `Camera`.
#[derive(Debug, Clone, Copy)]
pub struct CameraConfig {
    /// Onde a câmera está.
    pub posicao: Point3,
    /// Para onde ela olha.
    pub alvo: Point3,
    /// Qual direção é "para cima" (normalmente o eixo y).
    pub vup: Vec3,
    /// Ângulo de visão vertical, em graus. Menor = mais zoom.
    pub fov_vertical: f64,
    /// Largura / altura da imagem.
    pub proporcao: f64,
    /// Tamanho da lente. 0.0 = tudo em foco; maior = mais desfoque.
    pub abertura: f64,
    /// Distância em que os objetos ficam perfeitamente nítidos.
    pub distancia_foco: f64,
}

#[derive(Debug, Clone)]
pub struct Camera {
    origem: Point3,
    canto_inferior_esquerdo: Point3,
    horizontal: Vec3,
    vertical: Vec3,
    u: Vec3,
    v: Vec3,
    raio_lente: f64,
}

impl Camera {
    pub fn new(cfg: &CameraConfig) -> Self {
        let theta = cfg.fov_vertical.to_radians();
        let altura_janela = 2.0 * (theta / 2.0).tan();
        let largura_janela = cfg.proporcao * altura_janela;

        // Base ortonormal da câmera: w aponta para trás, u para a direita, v para cima.
        let w = (cfg.posicao - cfg.alvo).unit();
        let u = cfg.vup.cross(w).unit();
        let v = w.cross(u);

        let origem = cfg.posicao;
        let horizontal = cfg.distancia_foco * largura_janela * u;
        let vertical = cfg.distancia_foco * altura_janela * v;
        let canto_inferior_esquerdo =
            origem - horizontal / 2.0 - vertical / 2.0 - cfg.distancia_foco * w;

        Camera {
            origem,
            canto_inferior_esquerdo,
            horizontal,
            vertical,
            u,
            v,
            raio_lente: cfg.abertura / 2.0,
        }
    }

    /// `s` e `t` vão de 0.0 a 1.0: (0, 0) é o canto inferior esquerdo da imagem.
    pub fn get_ray(&self, s: f64, t: f64, rng: &mut Rng) -> Ray {
        // Com abertura > 0, cada raio sai de um ponto diferente da lente.
        // Objetos fora da distância de foco ficam borrados, como numa câmera real.
        let rd = self.raio_lente * rng.in_unit_disk();
        let deslocamento = self.u * rd.x + self.v * rd.y;
        let origem = self.origem + deslocamento;
        let alvo = self.canto_inferior_esquerdo + s * self.horizontal + t * self.vertical;
        Ray::new(origem, alvo - origem)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn raio_central_aponta_para_o_alvo() {
        let cfg = CameraConfig {
            posicao: Point3::new(3.0, 2.0, 1.0),
            alvo: Point3::new(0.0, 0.0, -1.0),
            vup: Vec3::new(0.0, 1.0, 0.0),
            fov_vertical: 40.0,
            proporcao: 16.0 / 9.0,
            abertura: 0.0,
            distancia_foco: 1.0,
        };
        let camera = Camera::new(&cfg);
        let raio = camera.get_ray(0.5, 0.5, &mut Rng::new(0));
        let esperado = (cfg.alvo - cfg.posicao).unit();
        assert!((raio.direction.unit() - esperado).length() < 1e-9);
    }
}

//! Materiais: decidem o que acontece quando um raio bate em um objeto.
//! Usamos um `enum`, um dos recursos mais úteis do Rust: cada variante
//! é um tipo de material com seus próprios dados.

use crate::hittable::HitRecord;
use crate::random::Rng;
use crate::ray::Ray;
use crate::texture::Textura;
use crate::vec3::{reflect, refract, Color};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Material {
    /// Superfície fosca (como giz ou papel): espalha a luz para todo lado.
    /// A cor vem de uma textura, então pode mudar de ponto para ponto.
    Difuso { textura: Textura },
    /// Superfície metálica: reflete como espelho.
    /// `aspereza` vai de 0.0 (espelho perfeito) a 1.0 (bem fosco).
    Metal { cor: Color, aspereza: f64 },
    /// Material transparente (vidro, água, diamante): reflete *e* refrata.
    /// `indice` é o índice de refração: ar ≈ 1.0, água ≈ 1.33, vidro ≈ 1.5.
    Vidro { indice: f64 },
    /// Fonte de luz: não reflete nada, só emite `cor`. Valores acima de 1.0
    /// são normais (uma lâmpada é bem mais clara que uma parede branca).
    Luz { cor: Color },
}

impl Material {
    /// Atalho para um material fosco de uma cor só.
    pub fn difuso(cor: Color) -> Material {
        Material::Difuso {
            textura: Textura::Solida(cor),
        }
    }

    /// A luz que a própria superfície emite (preto para tudo que não é `Luz`).
    pub fn emitida(&self) -> Color {
        match *self {
            Material::Luz { cor } => cor,
            _ => Color::zero(),
        }
    }

    /// Recebe o raio que chegou e devolve:
    ///   - `Some((cor, novo_raio))` se a luz continuar quicando
    ///   - `None` se a luz for absorvida
    pub fn scatter(&self, raio: &Ray, hit: &HitRecord, rng: &mut Rng) -> Option<(Color, Ray)> {
        match *self {
            Material::Difuso { textura } => {
                let mut direcao = hit.normal + rng.unit_vector();
                // Se a direção aleatória cancelar a normal, usa a própria normal.
                if direcao.near_zero() {
                    direcao = hit.normal;
                }
                Some((textura.valor(hit.p), Ray::new(hit.p, direcao)))
            }

            Material::Metal { cor, aspereza } => {
                let refletido = reflect(raio.direction.unit(), hit.normal);
                let direcao = refletido + aspereza.min(1.0) * rng.in_unit_sphere();
                // Só vale se o raio refletido sair para fora da superfície.
                if direcao.dot(hit.normal) > 0.0 {
                    Some((cor, Ray::new(hit.p, direcao)))
                } else {
                    None
                }
            }

            Material::Vidro { indice } => {
                // Entrando no vidro (ar → vidro) ou saindo (vidro → ar)?
                let razao = if hit.front_face { 1.0 / indice } else { indice };

                let direcao_unit = raio.direction.unit();
                let cos_theta = (-direcao_unit).dot(hit.normal).min(1.0);
                let sen_theta = (1.0 - cos_theta * cos_theta).sqrt();

                // Reflexão interna total: em ângulos rasantes a luz não consegue sair.
                let nao_pode_refratar = razao * sen_theta > 1.0;

                // Efeito Fresnel: quanto mais rasante o ângulo, mais o vidro vira espelho.
                // Sorteamos se este raio específico reflete ou refrata.
                let direcao =
                    if nao_pode_refratar || reflectancia(cos_theta, razao) > rng.next_f64() {
                        reflect(direcao_unit, hit.normal)
                    } else {
                        refract(direcao_unit, hit.normal, razao)
                    };

                // Vidro não absorve luz: atenuação branca.
                Some((Color::new(1.0, 1.0, 1.0), Ray::new(hit.p, direcao)))
            }

            // A luz só emite (veja `emitida`); o raio termina aqui.
            Material::Luz { .. } => None,
        }
    }
}

/// Aproximação de Schlick para a refletância de Fresnel.
fn reflectancia(cosseno: f64, razao: f64) -> f64 {
    let r0 = ((1.0 - razao) / (1.0 + razao)).powi(2);
    r0 + (1.0 - r0) * (1.0 - cosseno).powi(5)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::vec3::{Point3, Vec3};

    fn hit_no_chao(material: Material) -> HitRecord {
        HitRecord {
            p: Point3::zero(),
            normal: Vec3::new(0.0, 1.0, 0.0),
            t: 1.0,
            front_face: true,
            material,
        }
    }

    #[test]
    fn espelho_perfeito_reflete_exatamente() {
        let mat = Material::Metal {
            cor: Color::new(1.0, 1.0, 1.0),
            aspereza: 0.0,
        };
        let raio = Ray::new(Point3::new(-1.0, 1.0, 0.0), Vec3::new(1.0, -1.0, 0.0));
        let mut rng = Rng::new(1);
        let (_, refletido) = mat.scatter(&raio, &hit_no_chao(mat), &mut rng).unwrap();
        let esperado = Vec3::new(1.0, 1.0, 0.0).unit();
        assert!((refletido.direction - esperado).length() < 1e-9);
    }

    #[test]
    fn difuso_sempre_sai_para_fora_da_superficie() {
        let mat = Material::difuso(Color::new(0.5, 0.5, 0.5));
        let raio = Ray::new(Point3::new(0.0, 1.0, 0.0), Vec3::new(0.0, -1.0, 0.0));
        let mut rng = Rng::new(2);
        for _ in 0..1000 {
            let (_, novo) = mat.scatter(&raio, &hit_no_chao(mat), &mut rng).unwrap();
            assert!(novo.direction.dot(Vec3::new(0.0, 1.0, 0.0)) >= 0.0);
        }
    }

    /// Seno do ângulo entre a direção `d` e a normal `n` (ambas unitárias).
    fn seno(d: Vec3, n: Vec3) -> f64 {
        (1.0 - d.dot(n).powi(2)).max(0.0).sqrt()
    }

    #[test]
    fn vidro_reflexao_interna_total() {
        // Raio *dentro* do vidro (front_face = false) chegando rasante à
        // superfície: sen(θ) · 1.5 > 1, então a luz não consegue sair.
        let vidro = Material::Vidro { indice: 1.5 };
        let mut hit = hit_no_chao(vidro);
        hit.front_face = false;
        hit.normal = Vec3::new(0.0, -1.0, 0.0); // aponta contra o raio, para dentro
        let direcao = Vec3::new(1.0, 0.3, 0.0).unit(); // ~73° da normal
        let raio = Ray::new(Point3::new(-1.0, -0.3, 0.0), direcao);
        let esperado = reflect(direcao, hit.normal);

        let mut rng = Rng::new(3);
        for _ in 0..1000 {
            let (_, novo) = vidro.scatter(&raio, &hit, &mut rng).unwrap();
            assert!(
                (novo.direction - esperado).length() < 1e-9,
                "deveria sempre refletir"
            );
        }
    }

    #[test]
    fn vidro_de_frente_nao_desvia_o_raio() {
        // Luz entrando perpendicular: ou atravessa reto, ou volta reto (Fresnel ~4%).
        let vidro = Material::Vidro { indice: 1.5 };
        let raio = Ray::new(Point3::new(0.0, 1.0, 0.0), Vec3::new(0.0, -1.0, 0.0));
        let mut rng = Rng::new(4);
        let mut refletidos = 0;
        for _ in 0..10_000 {
            let (cor, novo) = vidro.scatter(&raio, &hit_no_chao(vidro), &mut rng).unwrap();
            assert_eq!(cor, Color::new(1.0, 1.0, 1.0), "vidro não absorve luz");
            let d = novo.direction.unit();
            if d.y > 0.0 {
                refletidos += 1;
                assert!((d - Vec3::new(0.0, 1.0, 0.0)).length() < 1e-9);
            } else {
                assert!((d - Vec3::new(0.0, -1.0, 0.0)).length() < 1e-9);
            }
        }
        // Fresnel de frente: ((1 − 1.5) / (1 + 1.5))² = 4%.
        let fracao = refletidos as f64 / 10_000.0;
        assert!((fracao - 0.04).abs() < 0.01, "refletiu {fracao}");
    }

    #[test]
    fn vidro_obedece_a_lei_de_snell() {
        // Do ar (n = 1) para o vidro (n = 1.5): sen(θ₁) = 1.5 · sen(θ₂).
        let vidro = Material::Vidro { indice: 1.5 };
        let hit = hit_no_chao(vidro);
        let direcao = Vec3::new(1.0, -1.0, 0.0).unit(); // 45°
        let raio = Ray::new(Point3::new(-1.0, 1.0, 0.0), direcao);
        let mut rng = Rng::new(5);
        let mut refratados = 0;
        for _ in 0..1000 {
            let (_, novo) = vidro.scatter(&raio, &hit, &mut rng).unwrap();
            let d = novo.direction.unit();
            if d.y < 0.0 {
                refratados += 1;
                let (sen1, sen2) = (seno(direcao, hit.normal), seno(d, hit.normal));
                assert!((sen1 - 1.5 * sen2).abs() < 1e-9);
                assert!(
                    sen2 < sen1,
                    "ao entrar no vidro, a luz se aproxima da normal"
                );
            }
        }
        assert!(refratados > 900, "a 45° quase toda a luz atravessa");
    }

    #[test]
    fn reflectancia_e_maior_em_angulo_rasante() {
        let de_frente = reflectancia(1.0, 1.0 / 1.5);
        let rasante = reflectancia(0.05, 1.0 / 1.5);
        assert!(rasante > de_frente);
        assert!((0.0..=1.0).contains(&de_frente));
    }
}

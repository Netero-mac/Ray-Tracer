//! Materiais: decidem o que acontece quando um raio bate em um objeto.
//! Usamos um `enum`, um dos recursos mais úteis do Rust: cada variante
//! é um tipo de material com seus próprios dados.

use crate::hittable::HitRecord;
use crate::random::Rng;
use crate::ray::Ray;
use crate::vec3::{reflect, refract, Color};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Material {
    /// Superfície fosca (como giz ou papel): espalha a luz para todo lado.
    Difuso { cor: Color },
    /// Superfície metálica: reflete como espelho.
    /// `aspereza` vai de 0.0 (espelho perfeito) a 1.0 (bem fosco).
    Metal { cor: Color, aspereza: f64 },
    /// Material transparente (vidro, água, diamante): reflete *e* refrata.
    /// `indice` é o índice de refração: ar ≈ 1.0, água ≈ 1.33, vidro ≈ 1.5.
    Vidro { indice: f64 },
}

impl Material {
    /// Atalho para um material fosco de uma cor só.
    pub fn difuso(cor: Color) -> Material {
        Material::Difuso { cor }
    }

    /// Recebe o raio que chegou e devolve:
    ///   - `Some((cor, novo_raio))` se a luz continuar quicando
    ///   - `None` se a luz for absorvida
    pub fn scatter(&self, raio: &Ray, hit: &HitRecord, rng: &mut Rng) -> Option<(Color, Ray)> {
        match *self {
            Material::Difuso { cor } => {
                let mut direcao = hit.normal + rng.unit_vector();
                // Se a direção aleatória cancelar a normal, usa a própria normal.
                if direcao.near_zero() {
                    direcao = hit.normal;
                }
                Some((cor, Ray::new(hit.p, direcao)))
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
        let mat = Material::Difuso {
            cor: Color::new(0.5, 0.5, 0.5),
        };
        let raio = Ray::new(Point3::new(0.0, 1.0, 0.0), Vec3::new(0.0, -1.0, 0.0));
        let mut rng = Rng::new(2);
        for _ in 0..1000 {
            let (_, novo) = mat.scatter(&raio, &hit_no_chao(mat), &mut rng).unwrap();
            assert!(novo.direction.dot(Vec3::new(0.0, 1.0, 0.0)) >= 0.0);
        }
    }

    #[test]
    fn reflectancia_e_maior_em_angulo_rasante() {
        let de_frente = reflectancia(1.0, 1.0 / 1.5);
        let rasante = reflectancia(0.05, 1.0 / 1.5);
        assert!(rasante > de_frente);
        assert!((0.0..=1.0).contains(&de_frente));
    }
}

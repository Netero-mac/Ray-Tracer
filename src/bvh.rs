//! BVH (Bounding Volume Hierarchy): uma árvore de "caixas" que acelera o ray tracing.
//!
//! Sem BVH, cada raio testa todos os objetos da cena. Com BVH, agrupamos objetos
//! próximos dentro de caixas, e caixas dentro de caixas maiores. Se o raio não
//! acerta uma caixa, pulamos *tudo* o que está dentro dela de uma vez só.
//! Com N objetos, o custo por raio cai de ~N testes para ~log₂(N).

use crate::hittable::{HitRecord, Hittable, Sphere};
use crate::ray::Ray;
use crate::vec3::{Point3, Vec3};

/// Caixa alinhada aos eixos (Axis-Aligned Bounding Box).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: Point3,
    pub max: Point3,
}

impl Aabb {
    /// A menor caixa que contém a esfera.
    pub fn da_esfera(esfera: &Sphere) -> Aabb {
        // `abs()` porque as "bolhas" de vidro usam raio negativo.
        let r = esfera.radius.abs();
        let raio = Vec3::new(r, r, r);
        Aabb {
            min: esfera.center - raio,
            max: esfera.center + raio,
        }
    }

    /// A menor caixa que contém as duas caixas.
    pub fn unir(self, outra: Aabb) -> Aabb {
        Aabb {
            min: self.min.min(outra.min),
            max: self.max.max(outra.max),
        }
    }

    /// Teste rápido "o raio passa por esta caixa?" (método dos slabs).
    /// Para cada eixo, calcula em que trecho do raio ele está entre as duas
    /// paredes da caixa. Se os três trechos se sobrepõem, o raio atravessa a caixa.
    pub fn hit(&self, raio: &Ray, mut t_min: f64, mut t_max: f64) -> bool {
        for eixo in 0..3 {
            let inverso = 1.0 / raio.direction.eixo(eixo);
            let origem = raio.origin.eixo(eixo);
            let mut t0 = (self.min.eixo(eixo) - origem) * inverso;
            let mut t1 = (self.max.eixo(eixo) - origem) * inverso;
            if inverso < 0.0 {
                std::mem::swap(&mut t0, &mut t1);
            }
            t_min = t_min.max(t0);
            t_max = t_max.min(t1);
            if t_max <= t_min {
                return false;
            }
        }
        true
    }

    fn eixo_mais_longo(&self) -> usize {
        let tamanho = self.max - self.min;
        if tamanho.x > tamanho.y && tamanho.x > tamanho.z {
            0
        } else if tamanho.y > tamanho.z {
            1
        } else {
            2
        }
    }
}

/// Um nó da árvore: ou é uma folha (uma esfera), ou tem dois filhos.
/// `Box` coloca os filhos no heap; sem ele o Rust não saberia o tamanho do enum.
#[derive(Debug, Clone)]
enum No {
    Folha {
        caixa: Aabb,
        esfera: Sphere,
    },
    Interno {
        caixa: Aabb,
        esquerda: Box<No>,
        direita: Box<No>,
    },
}

impl No {
    /// Constrói a árvore. `esferas` nunca está vazio.
    fn construir(mut esferas: Vec<Sphere>) -> No {
        if esferas.len() == 1 {
            let esfera = esferas.pop().unwrap();
            return No::Folha {
                caixa: Aabb::da_esfera(&esfera),
                esfera,
            };
        }

        // Caixa que envolve todas as esferas deste grupo.
        let caixa = esferas
            .iter()
            .map(Aabb::da_esfera)
            .reduce(Aabb::unir)
            .unwrap();

        // Ordena pelo eixo em que o grupo é mais "comprido" e corta no meio.
        let eixo = caixa.eixo_mais_longo();
        esferas.sort_by(|a, b| a.center.eixo(eixo).total_cmp(&b.center.eixo(eixo)));
        let metade_direita = esferas.split_off(esferas.len() / 2);

        No::Interno {
            caixa,
            esquerda: Box::new(No::construir(esferas)),
            direita: Box::new(No::construir(metade_direita)),
        }
    }

    fn caixa(&self) -> &Aabb {
        match self {
            No::Folha { caixa, .. } | No::Interno { caixa, .. } => caixa,
        }
    }

    fn hit(&self, raio: &Ray, t_min: f64, t_max: f64) -> Option<HitRecord> {
        if !self.caixa().hit(raio, t_min, t_max) {
            return None; // errou a caixa: nada aqui dentro pode ser atingido
        }
        match self {
            No::Folha { esfera, .. } => esfera.hit(raio, t_min, t_max),
            No::Interno {
                esquerda, direita, ..
            } => {
                let hit_esquerda = esquerda.hit(raio, t_min, t_max);
                // Se já acertamos algo à esquerda, à direita só interessa o que for mais perto.
                let limite = hit_esquerda.map_or(t_max, |h| h.t);
                let hit_direita = direita.hit(raio, t_min, limite);
                hit_direita.or(hit_esquerda)
            }
        }
    }
}

/// A cena organizada em árvore, pronta para renderizar rápido.
#[derive(Debug, Clone)]
pub struct Bvh {
    raiz: Option<No>,
    quantidade: usize,
}

impl Bvh {
    pub fn new(esferas: Vec<Sphere>) -> Self {
        let quantidade = esferas.len();
        let raiz = (!esferas.is_empty()).then(|| No::construir(esferas));
        Bvh { raiz, quantidade }
    }

    /// Quantos objetos existem na cena.
    pub fn len(&self) -> usize {
        self.quantidade
    }

    pub fn is_empty(&self) -> bool {
        self.quantidade == 0
    }
}

impl Hittable for Bvh {
    fn hit(&self, raio: &Ray, t_min: f64, t_max: f64) -> Option<HitRecord> {
        self.raiz.as_ref()?.hit(raio, t_min, t_max)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::hittable::World;
    use crate::material::Material;
    use crate::random::Rng;
    use crate::vec3::Color;

    #[test]
    fn caixa_detecta_raio_que_passa_e_que_erra() {
        let caixa = Aabb {
            min: Point3::new(-1.0, -1.0, -6.0),
            max: Point3::new(1.0, 1.0, -4.0),
        };
        let acerta = Ray::new(Point3::zero(), Vec3::new(0.0, 0.0, -1.0));
        let erra = Ray::new(Point3::zero(), Vec3::new(0.0, 1.0, 0.0));
        assert!(caixa.hit(&acerta, 0.0, f64::INFINITY));
        assert!(!caixa.hit(&erra, 0.0, f64::INFINITY));
    }

    #[test]
    fn bvh_vazia_nao_acerta_nada() {
        let bvh = Bvh::new(Vec::new());
        let raio = Ray::new(Point3::zero(), Vec3::new(0.0, 0.0, -1.0));
        assert!(bvh.is_empty());
        assert!(bvh.hit(&raio, 0.0, f64::INFINITY).is_none());
    }

    /// O teste mais importante: a BVH precisa dar exatamente o mesmo
    /// resultado que testar objeto por objeto, só que mais rápido.
    #[test]
    fn bvh_da_o_mesmo_resultado_que_a_lista_simples() {
        let mut rng = Rng::new(99);
        let mut mundo = World::new();
        for _ in 0..200 {
            let centro = Point3::new(
                rng.range(-10.0, 10.0),
                rng.range(-10.0, 10.0),
                rng.range(-10.0, 10.0),
            );
            let material = Material::Difuso {
                cor: Color::new(0.5, 0.5, 0.5),
            };
            mundo.add(Sphere::new(centro, rng.range(0.1, 1.0), material));
        }
        let bvh = Bvh::new(mundo.objetos.clone());

        for _ in 0..5_000 {
            let raio = Ray::new(rng.color(-12.0, 12.0), rng.unit_vector());
            let esperado = mundo.hit(&raio, 0.001, f64::INFINITY).map(|h| h.t);
            let obtido = bvh.hit(&raio, 0.001, f64::INFINITY).map(|h| h.t);
            assert_eq!(esperado, obtido);
        }
    }
}

//! Objetos que um raio pode atingir.

use crate::bvh::{Aabb, Limitado};
use crate::material::Material;
use crate::quad::Quad;
use crate::ray::Ray;
use crate::vec3::{Point3, Vec3};

/// Tudo o que pode ser atingido por um raio.
///
/// Um *trait* é como um contrato: qualquer tipo que implementar `hit` pode ser
/// usado pelo renderizador. Hoje temos `Sphere`, `World` (lista simples) e
/// `Bvh` (lista acelerada); amanhã poderia ser um triângulo ou um cubo.
pub trait Hittable {
    fn hit(&self, raio: &Ray, t_min: f64, t_max: f64) -> Option<HitRecord>;
}

/// Informações sobre o ponto onde um raio bateu em algo.
#[derive(Debug, Clone, Copy)]
pub struct HitRecord {
    /// Onde bateu.
    pub p: Point3,
    /// Vetor perpendicular à superfície, sempre apontando contra o raio.
    pub normal: Vec3,
    /// A que "distância" no raio.
    pub t: f64,
    /// `true` se o raio bateu do lado de fora do objeto.
    /// O vidro precisa saber disso para decidir se a luz está entrando ou saindo.
    pub front_face: bool,
    /// Do que o objeto é feito.
    pub material: Material,
}

#[derive(Debug, Clone)]
pub struct Sphere {
    pub center: Point3,
    pub radius: f64,
    pub material: Material,
}

impl Sphere {
    pub fn new(center: Point3, radius: f64, material: Material) -> Self {
        Sphere {
            center,
            radius,
            material,
        }
    }
}

impl Hittable for Sphere {
    /// Verifica se o raio acerta a esfera entre `t_min` e `t_max`.
    /// A matemática vem de resolver a equação de 2º grau (Bhaskara!)
    /// para |origem + t·direção − centro|² = raio².
    fn hit(&self, raio: &Ray, t_min: f64, t_max: f64) -> Option<HitRecord> {
        let oc = self.center - raio.origin;
        let a = raio.direction.length_squared();
        let h = raio.direction.dot(oc);
        let c = oc.length_squared() - self.radius * self.radius;

        let discriminante = h * h - a * c;
        if discriminante < 0.0 {
            return None; // o raio passa longe da esfera
        }
        let raiz_delta = discriminante.sqrt();

        // Tenta primeiro a interseção mais próxima; se não servir, a mais distante.
        let mut t = (h - raiz_delta) / a;
        if t <= t_min || t >= t_max {
            t = (h + raiz_delta) / a;
            if t <= t_min || t >= t_max {
                return None;
            }
        }

        let p = raio.at(t);
        // Truque: com raio negativo a normal aponta para dentro,
        // o que permite criar "bolhas" ocas de vidro.
        let normal_externa = (p - self.center) / self.radius;
        let front_face = raio.direction.dot(normal_externa) < 0.0;
        let normal = if front_face {
            normal_externa
        } else {
            -normal_externa
        };

        Some(HitRecord {
            p,
            normal,
            t,
            front_face,
            material: self.material,
        })
    }
}

impl Limitado for Sphere {
    fn caixa(&self) -> Aabb {
        // `abs()` porque as "bolhas" de vidro usam raio negativo.
        let r = self.radius.abs();
        let raio = Vec3::new(r, r, r);
        Aabb {
            min: self.center - raio,
            max: self.center + raio,
        }
    }
}

/// Qualquer objeto que pode estar numa cena.
///
/// Um `enum` em vez de `Box<dyn Hittable>`: os objetos ficam lado a lado na
/// memória (sem um ponteiro para cada um) e o `match` é bem barato.
#[derive(Debug, Clone)]
pub enum Objeto {
    Esfera(Sphere),
    Quad(Quad),
}

impl From<Sphere> for Objeto {
    fn from(esfera: Sphere) -> Self {
        Objeto::Esfera(esfera)
    }
}

impl From<Quad> for Objeto {
    fn from(quad: Quad) -> Self {
        Objeto::Quad(quad)
    }
}

impl Hittable for Objeto {
    fn hit(&self, raio: &Ray, t_min: f64, t_max: f64) -> Option<HitRecord> {
        match self {
            Objeto::Esfera(esfera) => esfera.hit(raio, t_min, t_max),
            Objeto::Quad(quad) => quad.hit(raio, t_min, t_max),
        }
    }
}

impl Limitado for Objeto {
    fn caixa(&self) -> Aabb {
        match self {
            Objeto::Esfera(esfera) => esfera.caixa(),
            Objeto::Quad(quad) => quad.caixa(),
        }
    }
}

/// O "mundo": a lista de todos os objetos da cena.
///
/// Testa o raio contra *todos* os objetos, um por um. É simples e correto,
/// mas fica lento com muitos objetos. Para isso existe a [`crate::bvh::Bvh`].
#[derive(Debug, Clone, Default)]
pub struct World {
    pub objetos: Vec<Objeto>,
}

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    /// Aceita uma esfera ou um quad (qualquer coisa que vire um `Objeto`).
    pub fn add(&mut self, objeto: impl Into<Objeto>) {
        self.objetos.push(objeto.into());
    }
}

impl Hittable for World {
    /// Devolve a colisão mais próxima da câmera (se houver).
    fn hit(&self, raio: &Ray, t_min: f64, t_max: f64) -> Option<HitRecord> {
        let mut mais_perto = None;
        let mut limite = t_max;

        for objeto in &self.objetos {
            if let Some(hit) = objeto.hit(raio, t_min, limite) {
                limite = hit.t;
                mais_perto = Some(hit);
            }
        }
        mais_perto
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::vec3::Color;

    fn esfera_na_frente() -> Sphere {
        let mat = Material::difuso(Color::new(0.5, 0.5, 0.5));
        Sphere::new(Point3::new(0.0, 0.0, -5.0), 1.0, mat)
    }

    #[test]
    fn raio_acerta_esfera_de_frente() {
        let raio = Ray::new(Point3::zero(), Vec3::new(0.0, 0.0, -1.0));
        let hit = esfera_na_frente().hit(&raio, 0.0, f64::INFINITY).unwrap();
        assert!((hit.t - 4.0).abs() < 1e-9);
        assert_eq!(hit.p, Point3::new(0.0, 0.0, -4.0));
        assert_eq!(hit.normal, Vec3::new(0.0, 0.0, 1.0));
        assert!(hit.front_face);
    }

    #[test]
    fn raio_errando_a_esfera() {
        let raio = Ray::new(Point3::zero(), Vec3::new(0.0, 1.0, 0.0));
        assert!(esfera_na_frente().hit(&raio, 0.0, f64::INFINITY).is_none());
    }

    #[test]
    fn raio_de_dentro_da_esfera_bate_pelo_lado_de_dentro() {
        let raio = Ray::new(Point3::new(0.0, 0.0, -5.0), Vec3::new(0.0, 0.0, -1.0));
        let hit = esfera_na_frente().hit(&raio, 0.0, f64::INFINITY).unwrap();
        assert!(!hit.front_face);
        // A normal é virada para continuar apontando contra o raio.
        assert_eq!(hit.normal, Vec3::new(0.0, 0.0, 1.0));
    }

    #[test]
    fn mundo_devolve_o_objeto_mais_proximo() {
        let mat = Material::difuso(Color::new(1.0, 1.0, 1.0));
        let mut mundo = World::new();
        mundo.add(Sphere::new(Point3::new(0.0, 0.0, -10.0), 1.0, mat));
        mundo.add(Sphere::new(Point3::new(0.0, 0.0, -3.0), 1.0, mat));

        let raio = Ray::new(Point3::zero(), Vec3::new(0.0, 0.0, -1.0));
        let hit = mundo.hit(&raio, 0.0, f64::INFINITY).unwrap();
        assert!((hit.t - 2.0).abs() < 1e-9);
    }
}

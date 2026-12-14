//! Quadriláteros (paralelogramos) e caixas feitas com eles.
//!
//! Um `Quad` é definido por um canto `q` e dois lados `u` e `v`:
//!
//! ```text
//!   q + v ●───────● q + u + v
//!         │       │
//!       v │       │
//!         │       │
//!       q ●───────● q + u
//!             u
//! ```
//!
//! Com `u` e `v` perpendiculares, ele é um retângulo: paredes, chão, luzes.

use crate::bvh::{Aabb, Limitado};
use crate::hittable::{HitRecord, Hittable};
use crate::material::Material;
use crate::ray::Ray;
use crate::vec3::{Point3, Vec3};

#[derive(Debug, Clone)]
pub struct Quad {
    q: Point3,
    u: Vec3,
    v: Vec3,
    /// Vetor auxiliar para achar as coordenadas (α, β) do ponto no quad.
    w: Vec3,
    /// Normal unitária do plano do quad.
    normal: Vec3,
    /// O plano do quad é `normal · p = d`.
    d: f64,
    pub material: Material,
}

impl Quad {
    pub fn new(q: Point3, u: Vec3, v: Vec3, material: Material) -> Self {
        let n = u.cross(v);
        let normal = n.unit();
        Quad {
            q,
            u,
            v,
            w: n / n.dot(n),
            normal,
            d: normal.dot(q),
            material,
        }
    }
}

impl Hittable for Quad {
    fn hit(&self, raio: &Ray, t_min: f64, t_max: f64) -> Option<HitRecord> {
        // 1) Onde o raio cruza o plano do quad?
        let denominador = self.normal.dot(raio.direction);
        if denominador.abs() < 1e-8 {
            return None; // raio paralelo ao plano
        }
        let t = (self.d - self.normal.dot(raio.origin)) / denominador;
        if t <= t_min || t >= t_max {
            return None;
        }

        // 2) Esse ponto está dentro do quad? Escrevemos o ponto como
        //    q + α·u + β·v; ele está dentro se α e β estiverem entre 0 e 1.
        let p = raio.at(t);
        let no_plano = p - self.q;
        let alfa = self.w.dot(no_plano.cross(self.v));
        let beta = self.w.dot(self.u.cross(no_plano));
        if !(0.0..=1.0).contains(&alfa) || !(0.0..=1.0).contains(&beta) {
            return None;
        }

        let front_face = raio.direction.dot(self.normal) < 0.0;
        Some(HitRecord {
            p,
            normal: if front_face {
                self.normal
            } else {
                -self.normal
            },
            t,
            front_face,
            material: self.material,
        })
    }
}

impl Limitado for Quad {
    fn caixa(&self) -> Aabb {
        let cantos = [
            self.q,
            self.q + self.u,
            self.q + self.v,
            self.q + self.u + self.v,
        ];
        let mut caixa = cantos
            .iter()
            .map(|&c| Aabb { min: c, max: c })
            .reduce(Aabb::unir)
            .unwrap();
        // Um quad alinhado aos eixos tem espessura zero numa direção; uma caixa
        // "achatada" pode ser pulada por erro de arredondamento. Damos uma folga.
        let folga = Vec3::new(1e-4, 1e-4, 1e-4);
        caixa.min = caixa.min - folga;
        caixa.max += folga;
        caixa
    }
}

/// Os 6 lados de uma caixa alinhada aos eixos, com cantos opostos `a` e `b`.
pub fn caixa(a: Point3, b: Point3, material: Material) -> [Quad; 6] {
    let min = a.min(b);
    let max = a.max(b);
    let dx = Vec3::new(max.x - min.x, 0.0, 0.0);
    let dy = Vec3::new(0.0, max.y - min.y, 0.0);
    let dz = Vec3::new(0.0, 0.0, max.z - min.z);
    [
        Quad::new(Point3::new(min.x, min.y, max.z), dx, dy, material), // frente
        Quad::new(Point3::new(max.x, min.y, max.z), -dz, dy, material), // direita
        Quad::new(Point3::new(max.x, min.y, min.z), -dx, dy, material), // fundo
        Quad::new(Point3::new(min.x, min.y, min.z), dz, dy, material), // esquerda
        Quad::new(Point3::new(min.x, max.y, max.z), dx, -dz, material), // topo
        Quad::new(Point3::new(min.x, min.y, min.z), dx, dz, material), // base
    ]
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::vec3::Color;

    /// Quadrado de lado 2 no plano z = −5, centrado no eixo z.
    fn quadrado() -> Quad {
        Quad::new(
            Point3::new(-1.0, -1.0, -5.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(0.0, 2.0, 0.0),
            Material::difuso(Color::new(0.5, 0.5, 0.5)),
        )
    }

    #[test]
    fn raio_acerta_o_meio_do_quad() {
        let raio = Ray::new(Point3::zero(), Vec3::new(0.0, 0.0, -1.0));
        let hit = quadrado().hit(&raio, 0.0, f64::INFINITY).unwrap();
        assert!((hit.t - 5.0).abs() < 1e-9);
        assert!(hit.front_face);
        assert_eq!(hit.normal, Vec3::new(0.0, 0.0, 1.0));
    }

    #[test]
    fn raio_passa_ao_lado_do_quad() {
        // Cruza o plano z = −5 em x = 1.5: fora do quadrado.
        let raio = Ray::new(Point3::zero(), Vec3::new(0.3, 0.0, -1.0));
        assert!(quadrado().hit(&raio, 0.0, f64::INFINITY).is_none());
    }

    #[test]
    fn raio_paralelo_nao_acerta() {
        let raio = Ray::new(Point3::new(0.0, 0.0, -5.0), Vec3::new(1.0, 0.0, 0.0));
        assert!(quadrado().hit(&raio, 0.0, f64::INFINITY).is_none());
    }

    #[test]
    fn raio_por_tras_ve_o_verso() {
        let raio = Ray::new(Point3::new(0.0, 0.0, -10.0), Vec3::new(0.0, 0.0, 1.0));
        let hit = quadrado().hit(&raio, 0.0, f64::INFINITY).unwrap();
        assert!(!hit.front_face);
        assert_eq!(hit.normal, Vec3::new(0.0, 0.0, -1.0));
    }

    #[test]
    fn caixa_e_fechada_por_todos_os_lados() {
        // De dentro de uma caixa, todo raio tem que bater numa das paredes.
        let lados = caixa(
            Point3::new(-1.0, -1.0, -1.0),
            Point3::new(1.0, 1.0, 1.0),
            Material::difuso(Color::new(0.5, 0.5, 0.5)),
        );
        let mut rng = crate::random::Rng::new(8);
        for _ in 0..2000 {
            let raio = Ray::new(Point3::zero(), rng.unit_vector());
            let acertos = lados
                .iter()
                .filter_map(|l| l.hit(&raio, 0.0, f64::INFINITY))
                .count();
            assert_eq!(acertos, 1, "direção {:?}", raio.direction);
        }
    }
}

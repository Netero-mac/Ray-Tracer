//! Vec3: um vetor de 3 números. Usamos o mesmo tipo para:
//!   - pontos no espaço (x, y, z)
//!   - direções (para onde um raio aponta)
//!   - cores (vermelho, verde, azul)

use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub};

// `Clone, Copy` deixam o Vec3 ser copiado como um número comum,
// então não precisamos nos preocupar com ownership ao usá-lo.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// Apelido para deixar claro quando o Vec3 é um ponto.
pub type Point3 = Vec3;
/// Apelido para deixar claro quando o Vec3 é uma cor (r, g, b entre 0 e 1).
pub type Color = Vec3;

impl Vec3 {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Vec3 { x, y, z }
    }

    pub const fn zero() -> Self {
        Vec3::new(0.0, 0.0, 0.0)
    }

    pub fn length_squared(self) -> f64 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    pub fn length(self) -> f64 {
        self.length_squared().sqrt()
    }

    /// Produto escalar: diz o quanto dois vetores "apontam para o mesmo lado".
    pub fn dot(self, outro: Vec3) -> f64 {
        self.x * outro.x + self.y * outro.y + self.z * outro.z
    }

    /// Produto vetorial: um vetor perpendicular aos dois. Usado pela câmera.
    pub fn cross(self, o: Vec3) -> Vec3 {
        Vec3::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    /// Vetor com o mesmo sentido, mas com comprimento 1.
    pub fn unit(self) -> Vec3 {
        self / self.length()
    }

    /// Acessa um eixo pelo número: 0 = x, 1 = y, 2 = z.
    pub fn eixo(self, i: usize) -> f64 {
        match i {
            0 => self.x,
            1 => self.y,
            _ => self.z,
        }
    }

    /// Menor valor de cada componente.
    pub fn min(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }

    /// Maior valor de cada componente.
    pub fn max(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }

    /// Verdadeiro se o vetor for praticamente (0, 0, 0).
    pub fn near_zero(self) -> bool {
        let s = 1e-8;
        self.x.abs() < s && self.y.abs() < s && self.z.abs() < s
    }
}

/// Reflete o vetor `v` em uma superfície com normal `n` (como um espelho).
pub fn reflect(v: Vec3, n: Vec3) -> Vec3 {
    v - 2.0 * v.dot(n) * n
}

/// Refração (lei de Snell): calcula como a luz "entorta" ao passar de um meio
/// para outro, por exemplo do ar para o vidro.
/// `uv` precisa ter comprimento 1; `razao` é índice_origem / índice_destino.
pub fn refract(uv: Vec3, n: Vec3, razao: f64) -> Vec3 {
    let cos_theta = (-uv).dot(n).min(1.0);
    let perpendicular = razao * (uv + cos_theta * n);
    let paralelo = -(1.0 - perpendicular.length_squared()).abs().sqrt() * n;
    perpendicular + paralelo
}

// ---- Operadores: permitem escrever `a + b`, `a * 2.0` etc. ----

impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl AddAssign for Vec3 {
    fn add_assign(&mut self, o: Vec3) {
        *self = *self + o;
    }
}

impl Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        Vec3::new(-self.x, -self.y, -self.z)
    }
}

// vetor * número
impl Mul<f64> for Vec3 {
    type Output = Vec3;
    fn mul(self, t: f64) -> Vec3 {
        Vec3::new(self.x * t, self.y * t, self.z * t)
    }
}

// número * vetor
impl Mul<Vec3> for f64 {
    type Output = Vec3;
    fn mul(self, v: Vec3) -> Vec3 {
        v * self
    }
}

// vetor * vetor (componente a componente) — útil para misturar cores
impl Mul<Vec3> for Vec3 {
    type Output = Vec3;
    fn mul(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}

impl Div<f64> for Vec3 {
    type Output = Vec3;
    fn div(self, t: f64) -> Vec3 {
        self * (1.0 / t)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn quase_igual(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-9
    }

    #[test]
    fn operadores_basicos() {
        let a = Vec3::new(1.0, 2.0, 3.0);
        let b = Vec3::new(4.0, 5.0, 6.0);
        assert_eq!(a + b, Vec3::new(5.0, 7.0, 9.0));
        assert_eq!(b - a, Vec3::new(3.0, 3.0, 3.0));
        assert_eq!(2.0 * a, Vec3::new(2.0, 4.0, 6.0));
        assert_eq!(a * b, Vec3::new(4.0, 10.0, 18.0));
        assert_eq!(-a, Vec3::new(-1.0, -2.0, -3.0));
    }

    #[test]
    fn produto_escalar_e_vetorial() {
        let x = Vec3::new(1.0, 0.0, 0.0);
        let y = Vec3::new(0.0, 1.0, 0.0);
        assert_eq!(x.dot(y), 0.0);
        assert_eq!(x.cross(y), Vec3::new(0.0, 0.0, 1.0));
    }

    #[test]
    fn vetor_unitario_tem_comprimento_1() {
        let v = Vec3::new(3.0, -4.0, 12.0).unit();
        assert!((v.length() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn reflexao_inverte_componente_normal() {
        let v = Vec3::new(1.0, -1.0, 0.0);
        let n = Vec3::new(0.0, 1.0, 0.0);
        assert_eq!(reflect(v, n), Vec3::new(1.0, 1.0, 0.0));
    }

    #[test]
    fn refracao_com_razao_1_nao_desvia() {
        // Mesmo índice dos dois lados: a luz segue reto.
        let v = Vec3::new(1.0, -1.0, 0.0).unit();
        let n = Vec3::new(0.0, 1.0, 0.0);
        assert!(quase_igual(refract(v, n, 1.0), v));
    }
}

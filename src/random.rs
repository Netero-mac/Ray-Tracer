//! Gerador de números aleatórios próprio (algoritmo "xorshift64").
//!
//! Por que não usar a crate `rand`? Assim a versão WebAssembly não precisa de
//! nenhuma dependência, e o resultado é *determinístico*: a mesma semente sempre
//! gera a mesma imagem, não importa quantas threads estejam renderizando.

use crate::vec3::Vec3;

#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        // "Embaralha" a semente (splitmix64) para que sementes parecidas,
        // como 1, 2, 3..., gerem sequências bem diferentes.
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        // O estado nunca pode ser 0, senão o gerador só devolve zeros.
        Rng { state: z.max(1) }
    }

    /// Número aleatório entre 0.0 (incluso) e 1.0 (excluso).
    pub fn next_f64(&mut self) -> f64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        // Usa os 53 bits mais altos para formar um f64 entre 0 e 1.
        (x >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Número aleatório entre `min` e `max`.
    pub fn range(&mut self, min: f64, max: f64) -> f64 {
        min + (max - min) * self.next_f64()
    }

    /// Cor aleatória com cada canal entre `min` e `max`.
    pub fn color(&mut self, min: f64, max: f64) -> Vec3 {
        Vec3::new(
            self.range(min, max),
            self.range(min, max),
            self.range(min, max),
        )
    }

    /// Ponto aleatório dentro de uma esfera de raio 1.
    pub fn in_unit_sphere(&mut self) -> Vec3 {
        loop {
            let p = self.color(-1.0, 1.0);
            if p.length_squared() < 1.0 {
                return p;
            }
        }
    }

    /// Ponto aleatório dentro de um disco de raio 1 (no plano z = 0).
    /// Usado para simular a lente da câmera (desfoque).
    pub fn in_unit_disk(&mut self) -> Vec3 {
        loop {
            let p = Vec3::new(self.range(-1.0, 1.0), self.range(-1.0, 1.0), 0.0);
            if p.length_squared() < 1.0 {
                return p;
            }
        }
    }

    /// Direção aleatória (vetor de comprimento 1).
    pub fn unit_vector(&mut self) -> Vec3 {
        loop {
            let p = self.in_unit_sphere();
            // Evita dividir por um número quase zero.
            if p.length_squared() > 1e-12 {
                return p.unit();
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn mesma_semente_mesma_sequencia() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        for _ in 0..100 {
            assert_eq!(a.next_f64(), b.next_f64());
        }
    }

    #[test]
    fn valores_ficam_no_intervalo() {
        let mut rng = Rng::new(0);
        for _ in 0..10_000 {
            let x = rng.next_f64();
            assert!((0.0..1.0).contains(&x));
            let y = rng.range(-2.0, 3.0);
            assert!((-2.0..3.0).contains(&y));
        }
    }

    #[test]
    fn media_proxima_de_meio() {
        let mut rng = Rng::new(123);
        let n = 100_000;
        let media: f64 = (0..n).map(|_| rng.next_f64()).sum::<f64>() / n as f64;
        assert!((media - 0.5).abs() < 0.01, "média = {media}");
    }
}

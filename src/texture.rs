//! Texturas: a cor de uma superfície pode variar de ponto para ponto.

use crate::vec3::{Color, Point3};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Textura {
    /// A mesma cor em toda a superfície.
    Solida(Color),
    /// Xadrez 3D: o espaço é dividido em cubos de lado `escala`, alternando
    /// entre duas cores. Funciona em qualquer forma, sem precisar "desembrulhar"
    /// a superfície, porque depende só da posição do ponto no espaço.
    Xadrez {
        escala: f64,
        par: Color,
        impar: Color,
    },
}

impl Textura {
    /// A cor da textura no ponto `p`.
    pub fn valor(&self, p: Point3) -> Color {
        match *self {
            Textura::Solida(cor) => cor,
            Textura::Xadrez { escala, par, impar } => {
                // Em qual "cubo" o ponto está, em cada eixo.
                let cubo = |c: f64| (c / escala).floor() as i64;
                let soma = cubo(p.x) + cubo(p.y) + cubo(p.z);
                // Como num tabuleiro: a cor troca a cada passo em qualquer eixo.
                if soma.rem_euclid(2) == 0 {
                    par
                } else {
                    impar
                }
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn solida_e_igual_em_todo_lugar() {
        let cor = Color::new(0.1, 0.2, 0.3);
        let t = Textura::Solida(cor);
        assert_eq!(t.valor(Point3::zero()), cor);
        assert_eq!(t.valor(Point3::new(-5.0, 3.0, 100.0)), cor);
    }

    #[test]
    fn xadrez_alterna_entre_vizinhos() {
        let (a, b) = (Color::new(1.0, 1.0, 1.0), Color::zero());
        let t = Textura::Xadrez {
            escala: 1.0,
            par: a,
            impar: b,
        };
        assert_eq!(t.valor(Point3::new(0.5, 0.5, 0.5)), a);
        assert_eq!(t.valor(Point3::new(1.5, 0.5, 0.5)), b);
        assert_eq!(t.valor(Point3::new(1.5, 1.5, 0.5)), a);
        // Também funciona com coordenadas negativas (por isso `floor` e `rem_euclid`).
        assert_eq!(t.valor(Point3::new(-0.5, 0.5, 0.5)), b);
        assert_eq!(t.valor(Point3::new(-1.5, 0.5, 0.5)), a);
    }
}

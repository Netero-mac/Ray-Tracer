//! Cenas prontas: cada uma monta o mundo (objetos) e posiciona a câmera.

use crate::bvh::Bvh;
use crate::camera::{Camera, CameraConfig};
use crate::hittable::{Objeto, Sphere, World};
use crate::material::Material;
use crate::quad::{caixa, Quad};
use crate::random::Rng;
use crate::render::Fundo;
use crate::texture::Textura;
use crate::vec3::{Color, Point3, Vec3};

/// As cenas disponíveis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CenaId {
    /// Três esferas (vidro, fosca e metal) sobre um chão.
    Classica,
    /// Dezenas de esferas aleatórias com três esferas grandes no meio.
    Aleatoria,
    /// A clássica "Cornell box": uma sala fechada iluminada só por uma luz no teto.
    Cornell,
}

impl CenaId {
    pub const TODAS: [CenaId; 3] = [CenaId::Classica, CenaId::Aleatoria, CenaId::Cornell];

    pub fn nome(self) -> &'static str {
        match self {
            CenaId::Classica => "classica",
            CenaId::Aleatoria => "aleatoria",
            CenaId::Cornell => "cornell",
        }
    }

    /// Converte o nome usado na linha de comando, ex.: `--cena aleatoria`.
    pub fn from_nome(nome: &str) -> Option<Self> {
        Self::TODAS.into_iter().find(|c| c.nome() == nome)
    }

    /// Converte o número enviado pelo JavaScript (0, 1, ...).
    pub fn from_indice(indice: u32) -> Option<Self> {
        Self::TODAS.get(indice as usize).copied()
    }

    /// Desfoque de lente sugerido. Fica aqui, num lugar só, para o terminal
    /// e a versão web usarem o mesmo valor.
    pub fn abertura_padrao(self) -> f64 {
        match self {
            CenaId::Classica => 0.0,
            CenaId::Aleatoria => 0.1,
            CenaId::Cornell => 0.0,
        }
    }

    /// Proporção (largura / altura) sugerida: a Cornell box é quadrada.
    pub fn proporcao_padrao(self) -> f64 {
        match self {
            CenaId::Classica | CenaId::Aleatoria => 16.0 / 9.0,
            CenaId::Cornell => 1.0,
        }
    }
}

/// Opções que o usuário pode ajustar em qualquer cena.
#[derive(Debug, Clone, Copy)]
pub struct OpcoesCena {
    /// Largura / altura da imagem.
    pub proporcao: f64,
    /// Gira a câmera ao redor do centro da cena, em graus.
    pub angulo: f64,
    /// Desfoque da lente (0.0 = tudo nítido).
    pub abertura: f64,
    /// Semente das cenas que sorteiam objetos (hoje, a aleatória).
    /// A mesma semente sempre gera a mesma cena.
    pub semente: u64,
}

/// Semente usada quando ninguém escolhe outra.
pub const SEMENTE_PADRAO: u64 = 2026;

impl Default for OpcoesCena {
    fn default() -> Self {
        OpcoesCena {
            proporcao: 16.0 / 9.0,
            angulo: 0.0,
            abertura: 0.0,
            semente: SEMENTE_PADRAO,
        }
    }
}

/// Uma cena pronta para renderizar.
///
/// `M` é o tipo do "mundo". Nas cenas prontas é sempre uma BVH de objetos;
/// os testes às vezes usam outro tipo (por exemplo, uma lista simples).
#[derive(Debug, Clone)]
pub struct Cena<M = Bvh<Objeto>> {
    /// Os objetos, já organizados numa BVH para renderizar rápido.
    pub mundo: M,
    pub camera: Camera,
    /// O que aparece onde não há objeto nenhum.
    pub fundo: Fundo,
}

pub fn construir(id: CenaId, opcoes: &OpcoesCena) -> Cena {
    let Montagem {
        mundo,
        posicao,
        alvo,
        fov,
        fundo,
    } = match id {
        CenaId::Classica => classica(),
        CenaId::Aleatoria => aleatoria(opcoes.semente),
        CenaId::Cornell => cornell(),
    };

    let posicao = orbitar(posicao, alvo, opcoes.angulo);
    let camera = Camera::new(&CameraConfig {
        posicao,
        alvo,
        vup: Vec3::new(0.0, 1.0, 0.0),
        fov_vertical: fov,
        proporcao: opcoes.proporcao,
        abertura: opcoes.abertura,
        // Foco exatamente no centro da cena.
        distancia_foco: (posicao - alvo).length(),
    });

    Cena {
        mundo: Bvh::new(mundo.objetos),
        camera,
        fundo,
    }
}

/// Gira `posicao` ao redor de `alvo` no plano horizontal (eixo y).
fn orbitar(posicao: Point3, alvo: Point3, graus: f64) -> Point3 {
    let (sen, cos) = graus.to_radians().sin_cos();
    let d = posicao - alvo;
    alvo + Vec3::new(d.x * cos - d.z * sen, d.y, d.x * sen + d.z * cos)
}

/// O que cada cena define: objetos, onde a câmera fica e para onde olha.
struct Montagem {
    mundo: World,
    posicao: Point3,
    alvo: Point3,
    /// Campo de visão vertical, em graus.
    fov: f64,
    fundo: Fundo,
}

fn classica() -> Montagem {
    let mut mundo = World::new();

    // Chão: uma esfera gigante.
    mundo.add(Sphere::new(
        Point3::new(0.0, -100.5, -1.0),
        100.0,
        Material::difuso(Color::new(0.8, 0.8, 0.0)),
    ));
    // Meio: azul fosca.
    mundo.add(Sphere::new(
        Point3::new(0.0, 0.0, -1.0),
        0.5,
        Material::difuso(Color::new(0.1, 0.2, 0.5)),
    ));
    // Esquerda: bolha de vidro (uma esfera de vidro com outra "negativa" dentro).
    mundo.add(Sphere::new(
        Point3::new(-1.0, 0.0, -1.0),
        0.5,
        Material::Vidro { indice: 1.5 },
    ));
    mundo.add(Sphere::new(
        Point3::new(-1.0, 0.0, -1.0),
        -0.4,
        Material::Vidro { indice: 1.5 },
    ));
    // Direita: metal dourado.
    mundo.add(Sphere::new(
        Point3::new(1.0, 0.0, -1.0),
        0.5,
        Material::Metal {
            cor: Color::new(0.8, 0.6, 0.2),
            aspereza: 0.1,
        },
    ));

    Montagem {
        mundo,
        posicao: Point3::new(-2.0, 2.0, 1.0),
        alvo: Point3::new(0.0, 0.0, -1.0),
        fov: 30.0,
        fundo: Fundo::Ceu,
    }
}

fn aleatoria(semente: u64) -> Montagem {
    let mut mundo = World::new();
    // Mesma semente, mesma cena "aleatória".
    let mut rng = Rng::new(semente);

    // Chão xadrez: uma esfera gigante com textura.
    mundo.add(Sphere::new(
        Point3::new(0.0, -1000.0, 0.0),
        1000.0,
        Material::Difuso {
            textura: Textura::Xadrez {
                escala: 0.32,
                par: Color::new(0.2, 0.3, 0.1),
                impar: Color::new(0.9, 0.9, 0.9),
            },
        },
    ));

    for a in -7..7 {
        for b in -7..7 {
            let centro = Point3::new(
                a as f64 + 0.9 * rng.next_f64(),
                0.2,
                b as f64 + 0.9 * rng.next_f64(),
            );
            if (centro - Point3::new(4.0, 0.2, 0.0)).length() <= 0.9 {
                continue;
            }

            let sorteio = rng.next_f64();
            let material = if sorteio < 0.75 {
                Material::difuso(rng.color(0.0, 1.0) * rng.color(0.0, 1.0))
            } else if sorteio < 0.92 {
                Material::Metal {
                    cor: rng.color(0.5, 1.0),
                    aspereza: rng.range(0.0, 0.5),
                }
            } else {
                Material::Vidro { indice: 1.5 }
            };
            mundo.add(Sphere::new(centro, 0.2, material));
        }
    }

    mundo.add(Sphere::new(
        Point3::new(0.0, 1.0, 0.0),
        1.0,
        Material::Vidro { indice: 1.5 },
    ));
    mundo.add(Sphere::new(
        Point3::new(-4.0, 1.0, 0.0),
        1.0,
        Material::difuso(Color::new(0.4, 0.2, 0.1)),
    ));
    mundo.add(Sphere::new(
        Point3::new(4.0, 1.0, 0.0),
        1.0,
        Material::Metal {
            cor: Color::new(0.7, 0.6, 0.5),
            aspereza: 0.0,
        },
    ));

    Montagem {
        mundo,
        posicao: Point3::new(13.0, 2.0, 3.0),
        alvo: Point3::new(0.0, 0.0, 0.0),
        fov: 20.0,
        fundo: Fundo::Ceu,
    }
}

fn cornell() -> Montagem {
    let mut mundo = World::new();
    let vermelho = Material::difuso(Color::new(0.65, 0.05, 0.05));
    let branco = Material::difuso(Color::new(0.73, 0.73, 0.73));
    let verde = Material::difuso(Color::new(0.12, 0.45, 0.15));
    // Mais forte que 1.0: é a única fonte de luz da cena.
    let luz = Material::Luz {
        cor: Color::new(4.0, 4.0, 4.0),
    };
    let x = |v: f64| Vec3::new(v, 0.0, 0.0);
    let y = |v: f64| Vec3::new(0.0, v, 0.0);
    let z = |v: f64| Vec3::new(0.0, 0.0, v);

    // Uma sala de 555 × 555 × 555, aberta só do lado da câmera.
    mundo.add(Quad::new(
        Point3::new(555.0, 0.0, 0.0),
        y(555.0),
        z(555.0),
        verde,
    ));
    mundo.add(Quad::new(Point3::zero(), y(555.0), z(555.0), vermelho));
    mundo.add(Quad::new(Point3::zero(), x(555.0), z(555.0), branco)); // chão
    mundo.add(Quad::new(
        Point3::new(555.0, 555.0, 555.0),
        x(-555.0),
        z(-555.0),
        branco,
    )); // teto
    mundo.add(Quad::new(
        Point3::new(0.0, 0.0, 555.0),
        x(555.0),
        y(555.0),
        branco,
    )); // fundo
        // A luz: um retângulo logo abaixo do teto. Ela é maior que a do livro
        // (300 × 300 em vez de 130 × 105) e menos intensa: como os raios acertam a
        // luz por sorte, uma luz maior é acertada mais vezes e a imagem sai com bem
        // menos ruído com as mesmas amostras.
    mundo.add(Quad::new(
        Point3::new(428.0, 554.0, 428.0),
        x(-300.0),
        z(-300.0),
        luz,
    ));

    // Uma caixa alta com uma esfera de metal em cima, e uma esfera de vidro.
    for lado in caixa(
        Point3::new(265.0, 0.0, 295.0),
        Point3::new(430.0, 330.0, 460.0),
        branco,
    ) {
        mundo.add(lado);
    }
    mundo.add(Sphere::new(
        Point3::new(347.5, 390.0, 377.5),
        60.0,
        Material::Metal {
            cor: Color::new(0.8, 0.85, 0.88),
            aspereza: 0.0,
        },
    ));
    mundo.add(Sphere::new(
        Point3::new(190.0, 90.0, 190.0),
        90.0,
        Material::Vidro { indice: 1.5 },
    ));

    Montagem {
        mundo,
        posicao: Point3::new(278.0, 278.0, -800.0),
        alvo: Point3::new(278.0, 278.0, 0.0),
        fov: 40.0,
        // Fora da sala é tudo escuro: a cena só tem a luz do teto.
        fundo: Fundo::Cor(Color::zero()),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nomes_e_indices_ida_e_volta() {
        for (i, cena) in CenaId::TODAS.into_iter().enumerate() {
            assert_eq!(CenaId::from_nome(cena.nome()), Some(cena));
            assert_eq!(CenaId::from_indice(i as u32), Some(cena));
        }
        assert_eq!(CenaId::from_nome("inexistente"), None);
        assert_eq!(CenaId::from_indice(99), None);
    }

    #[test]
    fn orbitar_mantem_a_distancia_ate_o_alvo() {
        let alvo = Point3::new(1.0, 0.0, -1.0);
        let posicao = Point3::new(-2.0, 2.0, 1.0);
        for graus in [0.0, 45.0, 90.0, 180.0, -60.0] {
            let nova = orbitar(posicao, alvo, graus);
            assert!(((nova - alvo).length() - (posicao - alvo).length()).abs() < 1e-9);
            assert_eq!(nova.y, posicao.y);
        }
    }

    #[test]
    fn cena_aleatoria_e_sempre_igual() {
        let a = construir(CenaId::Aleatoria, &OpcoesCena::default());
        let b = construir(CenaId::Aleatoria, &OpcoesCena::default());
        assert_eq!(a.mundo.len(), b.mundo.len());
        assert!(a.mundo.len() > 100);
    }

    #[test]
    fn sementes_diferentes_geram_cenas_diferentes() {
        let cena = |semente| {
            let opcoes = OpcoesCena {
                semente,
                ..OpcoesCena::default()
            };
            format!("{:?}", construir(CenaId::Aleatoria, &opcoes).mundo)
        };
        assert_eq!(cena(7), cena(7));
        assert_ne!(cena(7), cena(8));
    }
}

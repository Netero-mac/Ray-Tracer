//! BVH (Bounding Volume Hierarchy): uma árvore de "caixas" que acelera o ray tracing.
//!
//! Sem BVH, cada raio testa todos os objetos da cena. Com BVH, agrupamos objetos
//! próximos dentro de caixas, e caixas dentro de caixas maiores. Se o raio não
//! acerta uma caixa, pulamos *tudo* o que está dentro dela de uma vez só.
//! Com N objetos, o custo por raio cai de ~N testes para ~log₂(N).
//!
//! Detalhes de desempenho:
//! - Os nós ficam todos num único `Vec` (e não espalhados pela memória em `Box`es),
//!   o que aproveita melhor o cache do processador.
//! - O inverso da direção do raio é calculado uma vez por raio, não uma vez por caixa.
//! - Visitamos primeiro o filho mais próximo da origem do raio: se ele acertar
//!   algo, o limite `t_max` diminui e o filho mais distante costuma ser descartado
//!   logo no teste da caixa.

use crate::hittable::{HitRecord, Hittable};
use crate::ray::Ray;
use crate::vec3::{Point3, Vec3};

/// Caixa alinhada aos eixos (Axis-Aligned Bounding Box).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: Point3,
    pub max: Point3,
}

impl Aabb {
    /// A menor caixa que contém as duas caixas.
    pub fn unir(self, outra: Aabb) -> Aabb {
        Aabb {
            min: self.min.min(outra.min),
            max: self.max.max(outra.max),
        }
    }

    /// O ponto do meio da caixa.
    pub fn centro(&self) -> Point3 {
        0.5 * (self.min + self.max)
    }

    /// Teste rápido "o raio passa por esta caixa?" (método dos slabs).
    /// Para cada eixo, calcula em que trecho do raio ele está entre as duas
    /// paredes da caixa. Se os três trechos se sobrepõem, o raio atravessa a caixa.
    ///
    /// Recebe `inverso = 1 / direção` já calculado, porque dividir é bem mais
    /// lento que multiplicar e o mesmo raio testa dezenas de caixas.
    pub fn hit(&self, origem: Point3, inverso: Vec3, mut t_min: f64, mut t_max: f64) -> bool {
        for eixo in 0..3 {
            let o = origem.eixo(eixo);
            let inv = inverso.eixo(eixo);
            let t0 = (self.min.eixo(eixo) - o) * inv;
            let t1 = (self.max.eixo(eixo) - o) * inv;
            // `min`/`max` em vez de trocar t0 e t1: sem `if`, o processador agradece.
            t_min = t_min.max(t0.min(t1));
            t_max = t_max.min(t0.max(t1));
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

/// Algo que pode ser guardado na BVH: precisa saber o próprio tamanho.
pub trait Limitado {
    /// A menor caixa que contém o objeto.
    fn caixa(&self) -> Aabb;
}

/// Folhas com até este número de objetos. Menos objetos por folha = mais caixas
/// para testar; mais objetos = mais interseções caras. 2 foi o melhor nas medições.
const MAX_POR_FOLHA: usize = 2;

/// Um nó da árvore, guardado no `Vec` `nos`.
#[derive(Debug, Clone)]
struct No {
    caixa: Aabb,
    /// Folha: índice do primeiro objeto. Interno: índice do filho da direita
    /// (o da esquerda é sempre o nó seguinte, `indice_do_no + 1`).
    indice: u32,
    /// Quantos objetos a folha tem; 0 indica um nó interno.
    quantidade: u16,
    /// Eixo usado para dividir os filhos (só vale em nós internos).
    eixo: u8,
}

/// A cena organizada em árvore, pronta para renderizar rápido.
#[derive(Debug, Clone)]
pub struct Bvh<T> {
    nos: Vec<No>,
    objetos: Vec<T>,
}

impl<T: Limitado> Bvh<T> {
    pub fn new(mut objetos: Vec<T>) -> Self {
        let mut nos = Vec::with_capacity(2 * objetos.len());
        if !objetos.is_empty() {
            let n = objetos.len();
            construir(&mut nos, &mut objetos, 0, n);
        }
        Bvh { nos, objetos }
    }
}

impl<T> Bvh<T> {
    /// Quantos objetos existem na cena.
    pub fn len(&self) -> usize {
        self.objetos.len()
    }

    pub fn is_empty(&self) -> bool {
        self.objetos.is_empty()
    }
}

/// Constrói a subárvore dos objetos `inicio..fim` e devolve o índice do nó criado.
/// Os objetos são reordenados para que cada folha aponte para um trecho contínuo.
fn construir<T: Limitado>(nos: &mut Vec<No>, objetos: &mut [T], inicio: usize, fim: usize) -> u32 {
    let grupo = &mut objetos[inicio..fim];
    let caixa = grupo
        .iter()
        .map(Limitado::caixa)
        .reduce(Aabb::unir)
        .expect("grupo nunca é vazio");

    let indice = nos.len() as u32;
    if grupo.len() <= MAX_POR_FOLHA {
        nos.push(No {
            caixa,
            indice: inicio as u32,
            quantidade: grupo.len() as u16,
            eixo: 0,
        });
        return indice;
    }

    // Divide pelo eixo em que os *centros* estão mais espalhados. Usar os centros
    // (e não as caixas) evita que um objeto gigante, como o chão, atrapalhe a escolha.
    let centros = grupo
        .iter()
        .map(|o| {
            let c = o.caixa().centro();
            Aabb { min: c, max: c }
        })
        .reduce(Aabb::unir)
        .unwrap();
    let eixo = centros.eixo_mais_longo();

    // Corta no ponto médio do espaço (não na mediana dos objetos). Assim um
    // objeto isolado, como o chão da cena aleatória (centro em y = −1000), fica
    // sozinho de um lado em vez de arrastar metade das esferas para uma caixa
    // gigante que quase todo raio atravessa.
    let corte = centros.centro().eixo(eixo);
    let centro = |o: &T| o.caixa().centro().eixo(eixo);
    let mut meio = particionar(grupo, |o| centro(o) < corte);
    if meio == 0 || meio == grupo.len() {
        // Todos os centros do mesmo lado (ex.: centros iguais): divide na mediana.
        meio = grupo.len() / 2;
        grupo.select_nth_unstable_by(meio, |a, b| centro(a).total_cmp(&centro(b)));
    }

    // Reserva o lugar do nó; o filho da direita só é conhecido depois da esquerda.
    nos.push(No {
        caixa,
        indice: 0,
        quantidade: 0,
        eixo: eixo as u8,
    });
    construir(nos, objetos, inicio, inicio + meio);
    let direita = construir(nos, objetos, inicio + meio, fim);
    nos[indice as usize].indice = direita;
    indice
}

/// Move para o começo os itens em que `antes` é verdadeiro e devolve quantos são.
fn particionar<T>(itens: &mut [T], antes: impl Fn(&T) -> bool) -> usize {
    let mut fronteira = 0;
    for i in 0..itens.len() {
        if antes(&itens[i]) {
            itens.swap(i, fronteira);
            fronteira += 1;
        }
    }
    fronteira
}

impl<T: Hittable> Hittable for Bvh<T> {
    fn hit(&self, raio: &Ray, t_min: f64, t_max: f64) -> Option<HitRecord> {
        if self.nos.is_empty() {
            return None;
        }
        let d = raio.direction;
        let inverso = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);

        let mut mais_perto = None;
        let mut limite = t_max;

        // Pilha de nós ainda por visitar (sem recursão). 64 níveis bastam para
        // uma árvore balanceada com bem mais objetos do que cabem na memória.
        let mut pilha = [0u32; 64];
        let mut topo = 1; // a raiz (nó 0) já está na pilha

        while topo > 0 {
            topo -= 1;
            let indice = pilha[topo];
            let no = &self.nos[indice as usize];
            if !no.caixa.hit(raio.origin, inverso, t_min, limite) {
                continue; // errou a caixa: nada aqui dentro pode ser atingido
            }

            if no.quantidade > 0 {
                let primeiro = no.indice as usize;
                for objeto in &self.objetos[primeiro..primeiro + no.quantidade as usize] {
                    if let Some(hit) = objeto.hit(raio, t_min, limite) {
                        limite = hit.t;
                        mais_perto = Some(hit);
                    }
                }
            } else {
                // A esquerda tem os centros menores no eixo da divisão. Se o raio
                // anda no sentido negativo desse eixo, a direita está mais perto.
                let esquerda = indice + 1;
                let direita = no.indice;
                let (perto, longe) = if inverso.eixo(no.eixo as usize) < 0.0 {
                    (direita, esquerda)
                } else {
                    (esquerda, direita)
                };
                // Empilha o mais longe primeiro, para o mais perto sair antes.
                pilha[topo] = longe;
                pilha[topo + 1] = perto;
                topo += 2;
            }
        }
        mais_perto
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::hittable::{Sphere, World};
    use crate::material::Material;
    use crate::random::Rng;
    use crate::vec3::Color;

    fn caixa_de_teste() -> Aabb {
        Aabb {
            min: Point3::new(-1.0, -1.0, -6.0),
            max: Point3::new(1.0, 1.0, -4.0),
        }
    }

    fn inverso(d: Vec3) -> Vec3 {
        Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z)
    }

    #[test]
    fn caixa_detecta_raio_que_passa_e_que_erra() {
        let caixa = caixa_de_teste();
        let acerta = inverso(Vec3::new(0.0, 0.0, -1.0));
        let erra = inverso(Vec3::new(0.0, 1.0, 0.0));
        assert!(caixa.hit(Point3::zero(), acerta, 0.0, f64::INFINITY));
        assert!(!caixa.hit(Point3::zero(), erra, 0.0, f64::INFINITY));
    }

    #[test]
    fn caixa_respeita_o_limite_t_max() {
        // A caixa começa em t = 4: com t_max = 3, o raio "acaba" antes de chegar.
        let caixa = caixa_de_teste();
        let d = inverso(Vec3::new(0.0, 0.0, -1.0));
        assert!(!caixa.hit(Point3::zero(), d, 0.0, 3.0));
        assert!(caixa.hit(Point3::zero(), d, 0.0, 4.5));
    }

    #[test]
    fn bvh_vazia_nao_acerta_nada() {
        let bvh: Bvh<Sphere> = Bvh::new(Vec::new());
        let raio = Ray::new(Point3::zero(), Vec3::new(0.0, 0.0, -1.0));
        assert!(bvh.is_empty());
        assert!(bvh.hit(&raio, 0.0, f64::INFINITY).is_none());
    }

    /// O teste mais importante: a BVH precisa dar exatamente o mesmo
    /// resultado que testar objeto por objeto, só que mais rápido.
    #[test]
    fn bvh_da_o_mesmo_resultado_que_a_lista_simples() {
        let mut rng = Rng::new(99);
        for quantidade in [1, 2, 3, 7, 200] {
            let mut mundo = World::new();
            for _ in 0..quantidade {
                let centro = Point3::new(
                    rng.range(-10.0, 10.0),
                    rng.range(-10.0, 10.0),
                    rng.range(-10.0, 10.0),
                );
                let material = Material::difuso(Color::new(0.5, 0.5, 0.5));
                mundo.add(Sphere::new(centro, rng.range(0.1, 1.0), material));
            }
            let bvh = Bvh::new(mundo.objetos.clone());
            assert_eq!(bvh.len(), quantidade);

            for _ in 0..5_000 {
                let raio = Ray::new(rng.color(-12.0, 12.0), rng.unit_vector());
                let esperado = mundo.hit(&raio, 0.001, f64::INFINITY).map(|h| h.t);
                let obtido = bvh.hit(&raio, 0.001, f64::INFINITY).map(|h| h.t);
                assert_eq!(esperado, obtido);
            }
        }
    }

    /// Raios paralelos a um eixo têm `1 / 0 = infinito` na direção: precisa funcionar.
    #[test]
    fn bvh_com_raios_paralelos_aos_eixos() {
        let mat = Material::difuso(Color::new(0.5, 0.5, 0.5));
        let esferas: Vec<_> = (0..10)
            .map(|i| Sphere::new(Point3::new(i as f64 * 3.0, 0.0, 0.0), 1.0, mat))
            .collect();
        let bvh = Bvh::new(esferas);
        let raio = Ray::new(Point3::new(-5.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0));
        let hit = bvh.hit(&raio, 0.001, f64::INFINITY).unwrap();
        assert!((hit.t - 4.0).abs() < 1e-9);
        let raio = Ray::new(Point3::new(9.0, 5.0, 0.0), Vec3::new(0.0, -1.0, 0.0));
        let hit = bvh.hit(&raio, 0.001, f64::INFINITY).unwrap();
        assert!((hit.t - 4.0).abs() < 1e-9);
    }
}

//! O coração do ray tracer: calcula a cor de cada pixel.

use crate::hittable::Hittable;
use crate::random::Rng;
use crate::ray::Ray;
use crate::scene::Cena;
use crate::vec3::Color;

/// Configurações de qualidade da imagem.
#[derive(Debug, Clone, Copy)]
pub struct RenderConfig {
    pub largura: u32,
    pub altura: u32,
    /// Raios por pixel. Mais amostras = menos "chuvisco", mais lento.
    pub amostras: u32,
    /// Quantas vezes um raio pode quicar antes de desistirmos dele.
    pub profundidade: u32,
}

/// A roleta russa só começa depois destes quiques: os primeiros são os que
/// mais aparecem na imagem, então sempre os calculamos.
const QUIQUES_SEM_ROLETA: u32 = 3;

/// O que o raio "vê" quando não bate em nada.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fundo {
    /// Degradê de branco (horizonte) para azul (topo). Ilumina a cena toda.
    Ceu,
    /// Uma cor fixa. Com preto, só as luzes (`Material::Luz`) iluminam a cena.
    Cor(Color),
}

impl Fundo {
    pub fn cor(&self, raio: &Ray) -> Color {
        match *self {
            Fundo::Ceu => {
                let direcao = raio.direction.unit();
                let t = 0.5 * (direcao.y + 1.0);
                (1.0 - t) * Color::new(1.0, 1.0, 1.0) + t * Color::new(0.5, 0.7, 1.0)
            }
            Fundo::Cor(cor) => cor,
        }
    }
}

/// Calcula a cor que um raio "enxerga".
///
/// O raio quica de objeto em objeto. A cada quique, o material absorve parte
/// da luz (`atenuacao`). Se o raio bate numa luz, ou escapa para o fundo, essa
/// luz chega à câmera multiplicada por tudo o que foi absorvido no caminho.
pub fn ray_color<H: Hittable + ?Sized>(
    raio: &Ray,
    mundo: &H,
    fundo: Fundo,
    rng: &mut Rng,
    profundidade: u32,
) -> Color {
    ray_color_com_roleta(raio, mundo, fundo, rng, profundidade, QUIQUES_SEM_ROLETA)
}

/// `ray_color` com a roleta começando no quique `inicio_roleta`
/// (`u32::MAX` desliga a roleta; usado nos testes).
fn ray_color_com_roleta<H: Hittable + ?Sized>(
    raio: &Ray,
    mundo: &H,
    fundo: Fundo,
    rng: &mut Rng,
    profundidade: u32,
    inicio_roleta: u32,
) -> Color {
    let mut raio = *raio;
    let mut atenuacao = Color::new(1.0, 1.0, 1.0);
    // Luz recolhida até agora (das superfícies que emitem luz).
    let mut luz = Color::zero();

    for quique in 0..profundidade {
        // 0.001 em vez de 0.0 evita que o raio bata na própria superfície de onde saiu.
        let Some(hit) = mundo.hit(&raio, 0.001, f64::INFINITY) else {
            return luz + atenuacao * fundo.cor(&raio);
        };
        luz += atenuacao * hit.material.emitida();
        match hit.material.scatter(&raio, &hit, rng) {
            Some((cor, novo_raio)) => {
                atenuacao = atenuacao * cor;
                raio = novo_raio;

                // Roleta russa: um raio que já perdeu quase toda a energia
                // contribui pouco, mas custa o mesmo para seguir. Depois de
                // alguns quiques, ele continua com probabilidade `p` (maior
                // quanto mais energia tiver). Quem continua tem a energia
                // dividida por `p`, então a média final não muda (sem viés):
                // só gastamos menos tempo com raios que quase não importam.
                if quique >= inicio_roleta {
                    let p = atenuacao.x.max(atenuacao.y).max(atenuacao.z).min(0.95);
                    if rng.next_f64() >= p {
                        return luz;
                    }
                    atenuacao = atenuacao / p;
                }
            }
            None => return luz, // absorvido (ou bateu numa luz): o caminho acaba
        }
    }

    // Quicou demais: o resto da luz se perde.
    luz
}

/// Converte a soma das amostras em 3 bytes (0–255), com correção gama.
pub fn cor_para_bytes(soma: Color, amostras: u32) -> [u8; 3] {
    let escala = 1.0 / amostras as f64;
    // A raiz quadrada é a "correção gama": sem ela a imagem fica escura demais.
    let canal = |c: f64| (256.0 * (c * escala).sqrt().clamp(0.0, 0.999)) as u8;
    [canal(soma.x), canal(soma.y), canal(soma.z)]
}

/// Semente aleatória da linha `j` na passada `passada`.
///
/// Cada linha tem a própria semente. Por isso o resultado é idêntico não importa
/// a ordem em que as linhas são calculadas, nem quantas threads trabalham ao
/// mesmo tempo. A passada 0 usa a mesma semente que o render de uma vez só.
pub fn semente(j: u32, passada: u32) -> u64 {
    ((passada as u64) << 32) | j as u64
}

/// Soma `amostras` novas amostras em cada pixel da linha `j` (`j = 0` é a de cima).
///
/// `soma` tem um `Color` por pixel e *acumula*: chamar duas vezes com sementes
/// diferentes é o mesmo que tirar o dobro de amostras. É isso que permite a
/// renderização progressiva da versão web.
#[allow(clippy::too_many_arguments)]
pub fn acumular_linha<H: Hittable>(
    cena: &Cena<H>,
    cfg: &RenderConfig,
    j: u32,
    amostras: u32,
    semente: u64,
    soma: &mut [Color],
) {
    let mut rng = Rng::new(semente);
    let linha_de_baixo = cfg.altura - 1 - j;
    let largura = cfg.largura as f64;
    let altura = cfg.altura as f64;

    for (i, pixel) in soma.iter_mut().enumerate() {
        // Antialiasing: vários raios levemente deslocados dentro do pixel.
        // O pixel `i` cobre o trecho [i, i + 1) de um total de `largura` pixels,
        // então dividimos por `largura` para que `s` e `t` fiquem entre 0 e 1.
        for _ in 0..amostras {
            let s = (i as f64 + rng.next_f64()) / largura;
            let t = (linha_de_baixo as f64 + rng.next_f64()) / altura;
            let raio = cena.camera.get_ray(s, t, &mut rng);
            *pixel += ray_color(&raio, &cena.mundo, cena.fundo, &mut rng, cfg.profundidade);
        }
    }
}

/// Como os pixels são guardados em bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formato {
    /// 3 bytes por pixel (vermelho, verde, azul), como no PNG do terminal.
    Rgb,
    /// 4 bytes por pixel (o último é a opacidade), como o `<canvas>` espera.
    Rgba,
}

impl Formato {
    pub fn bytes_por_pixel(self) -> usize {
        match self {
            Formato::Rgb => 3,
            Formato::Rgba => 4,
        }
    }
}

/// Converte as somas de uma linha em bytes no `formato` pedido.
pub fn escrever_linha(soma: &[Color], amostras: u32, saida: &mut [u8], formato: Formato) {
    let bytes = formato.bytes_por_pixel();
    for (cor, pixel) in soma.iter().zip(saida.chunks_exact_mut(bytes)) {
        pixel[..3].copy_from_slice(&cor_para_bytes(*cor, amostras));
        if formato == Formato::Rgba {
            pixel[3] = 255; // totalmente opaco
        }
    }
}

/// Renderiza uma linha da imagem de uma vez, com `cfg.amostras` amostras por pixel.
pub fn render_linha<H: Hittable>(
    cena: &Cena<H>,
    cfg: &RenderConfig,
    j: u32,
    saida: &mut [u8],
    formato: Formato,
) {
    let mut soma = vec![Color::zero(); cfg.largura as usize];
    acumular_linha(cena, cfg, j, cfg.amostras, semente(j, 0), &mut soma);
    escrever_linha(&soma, cfg.amostras, saida, formato);
}

/// Renderiza a imagem inteira em RGB.
///
/// `ao_terminar_linha` é chamado a cada linha pronta (útil para barra de progresso).
/// No terminal as linhas são divididas entre todos os núcleos do processador.
pub fn render<H, F>(cena: &Cena<H>, cfg: &RenderConfig, ao_terminar_linha: F) -> Vec<u8>
where
    H: Hittable + Sync,
    F: Fn() + Sync,
{
    let largura_linha = cfg.largura as usize * Formato::Rgb.bytes_por_pixel();
    let mut pixels = vec![0u8; largura_linha * cfg.altura as usize];

    let renderizar = |(j, linha): (usize, &mut [u8])| {
        render_linha(cena, cfg, j as u32, linha, Formato::Rgb);
        ao_terminar_linha();
    };

    // Versão paralela: `par_chunks_mut` entrega cada linha para uma thread livre.
    // O Rust garante, em tempo de compilação, que duas threads nunca escrevem
    // na mesma linha ao mesmo tempo.
    #[cfg(not(target_arch = "wasm32"))]
    {
        use rayon::prelude::*;
        pixels
            .par_chunks_mut(largura_linha)
            .enumerate()
            .for_each(renderizar);
    }

    // No WebAssembly não há threads aqui: o paralelismo é feito com Web Workers.
    #[cfg(target_arch = "wasm32")]
    pixels
        .chunks_mut(largura_linha)
        .enumerate()
        .for_each(renderizar);

    pixels
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::hittable::World;

    #[test]
    fn preto_continua_preto_e_branco_satura() {
        assert_eq!(cor_para_bytes(Color::zero(), 10), [0, 0, 0]);
        assert_eq!(
            cor_para_bytes(Color::new(50.0, 50.0, 50.0), 10),
            [255, 255, 255]
        );
    }

    /// Os raios do pixel mais à direita e da linha de baixo precisam cair dentro
    /// da "janela" da câmera (s e t entre 0 e 1), sem esticar a imagem.
    #[test]
    fn raios_ficam_dentro_da_janela_da_camera() {
        use crate::camera::{Camera, CameraConfig};
        use crate::hittable::{HitRecord, Hittable};
        use crate::vec3::{Point3, Vec3};
        use std::cell::RefCell;

        /// Mundo vazio que só anota a direção de cada raio da câmera.
        struct Espiao(RefCell<Vec<Vec3>>);
        impl Hittable for Espiao {
            fn hit(&self, raio: &Ray, _: f64, _: f64) -> Option<HitRecord> {
                self.0.borrow_mut().push(raio.direction.unit());
                None
            }
        }

        // Câmera olhando para -z com FOV de 90°: a janela vai de -1 a 1 em y,
        // e de -2 a 2 em x (proporção 2:1), a uma distância 1.
        let camera = Camera::new(&CameraConfig {
            posicao: Point3::zero(),
            alvo: Point3::new(0.0, 0.0, -1.0),
            vup: Vec3::new(0.0, 1.0, 0.0),
            fov_vertical: 90.0,
            proporcao: 2.0,
            abertura: 0.0,
            distancia_foco: 1.0,
        });
        let cfg = RenderConfig {
            largura: 4,
            altura: 2,
            amostras: 50,
            profundidade: 1,
        };
        let cena = Cena {
            mundo: Espiao(RefCell::new(Vec::new())),
            camera,
            fundo: Fundo::Ceu,
        };
        let mut linha = vec![0u8; 4 * 3];
        for j in 0..cfg.altura {
            render_linha(&cena, &cfg, j, &mut linha, Formato::Rgb);
        }

        for d in cena.mundo.0.borrow().iter() {
            // Projeta no plano z = -1 para ler a posição na janela.
            let (x, y) = (d.x / -d.z, d.y / -d.z);
            assert!((-2.0..=2.0).contains(&x), "x = {x} saiu da janela");
            assert!((-1.0..=1.0).contains(&y), "y = {y} saiu da janela");
        }
    }

    /// A versão web soma amostras em passadas. A soma tem que acumular de verdade,
    /// e a passada 0 tem que bater com o render de uma vez só.
    #[test]
    fn acumular_em_passadas_soma_as_amostras() {
        use crate::scene::{construir, CenaId, OpcoesCena};
        let cena = construir(CenaId::Classica, &OpcoesCena::default());
        let cfg = RenderConfig {
            largura: 16,
            altura: 9,
            amostras: 3,
            profundidade: 5,
        };
        let j = 4;

        let mut de_uma_vez = vec![0u8; 16 * 3];
        render_linha(&cena, &cfg, j, &mut de_uma_vez, Formato::Rgb);

        let mut soma = vec![Color::zero(); 16];
        acumular_linha(&cena, &cfg, j, 3, semente(j, 0), &mut soma);
        let mut passada_0 = vec![0u8; 16 * 3];
        escrever_linha(&soma, 3, &mut passada_0, Formato::Rgb);
        assert_eq!(de_uma_vez, passada_0);

        // Mais uma passada: a soma só pode crescer (cores nunca são negativas).
        let antes = soma.clone();
        acumular_linha(&cena, &cfg, j, 2, semente(j, 1), &mut soma);
        for (a, d) in antes.iter().zip(&soma) {
            assert!(d.x >= a.x && d.y >= a.y && d.z >= a.z);
        }
        assert_ne!(antes, soma);
    }

    /// A roleta russa economiza tempo, mas não pode mudar a cor média.
    #[test]
    fn roleta_russa_nao_muda_a_media() {
        use crate::scene::{construir, CenaId, OpcoesCena};
        use crate::vec3::Vec3;
        let cena = construir(CenaId::Classica, &OpcoesCena::default());
        let mut rng = Rng::new(5);
        let media = |inicio_roleta: u32, rng: &mut Rng| {
            let n = 200_000;
            let mut soma = Color::zero();
            for _ in 0..n {
                // Raios saindo de dentro da bolha de vidro: muitos quiques.
                let raio = Ray::new(Vec3::new(-1.0, 0.0, -1.0), rng.unit_vector());
                soma +=
                    ray_color_com_roleta(&raio, &cena.mundo, cena.fundo, rng, 50, inicio_roleta);
            }
            soma / n as f64
        };
        let com = media(0, &mut rng); // roleta desde o 1º quique: o caso mais extremo
        let sem = media(u32::MAX, &mut rng);
        for (a, b) in [(com.x, sem.x), (com.y, sem.y), (com.z, sem.z)] {
            assert!((a - b).abs() / b < 0.02, "com roleta {com:?}, sem {sem:?}");
        }
    }

    #[test]
    fn mundo_vazio_mostra_o_ceu() {
        let mundo = World::new();
        let olhando_para_cima = Ray::new(Color::zero(), Color::new(0.0, 1.0, 0.0));
        let cor = ray_color(&olhando_para_cima, &mundo, Fundo::Ceu, &mut Rng::new(0), 10);
        assert_eq!(cor, Color::new(0.5, 0.7, 1.0));
    }

    #[test]
    fn fundo_preto_sem_luz_e_tudo_preto() {
        use crate::hittable::Sphere;
        use crate::material::Material;
        let mut mundo = World::new();
        mundo.add(Sphere::new(
            Color::new(0.0, 0.0, -2.0),
            1.0,
            Material::difuso(Color::new(0.9, 0.9, 0.9)),
        ));
        let preto = Fundo::Cor(Color::zero());
        let mut rng = Rng::new(1);
        for _ in 0..100 {
            let raio = Ray::new(Color::zero(), rng.unit_vector());
            assert_eq!(ray_color(&raio, &mundo, preto, &mut rng, 10), Color::zero());
        }
    }

    #[test]
    fn olhar_direto_para_a_luz_mostra_a_cor_dela() {
        use crate::material::Material;
        use crate::quad::Quad;
        let mut mundo = World::new();
        let cor_da_luz = Color::new(4.0, 3.0, 2.0);
        mundo.add(Quad::new(
            Color::new(-1.0, -1.0, -3.0),
            Color::new(2.0, 0.0, 0.0),
            Color::new(0.0, 2.0, 0.0),
            Material::Luz { cor: cor_da_luz },
        ));
        let raio = Ray::new(Color::zero(), Color::new(0.0, 0.0, -1.0));
        let preto = Fundo::Cor(Color::zero());
        assert_eq!(
            ray_color(&raio, &mundo, preto, &mut Rng::new(0), 10),
            cor_da_luz
        );
    }

    /// Luz que bate numa parede e depois chega à câmera é multiplicada pela
    /// cor da parede: a parede "tinge" a luz.
    #[test]
    fn luz_refletida_e_tingida_pela_superficie() {
        use crate::material::Material;
        use crate::quad::Quad;
        let cor_parede = Color::new(0.5, 0.25, 1.0);
        let mut mundo = World::new();
        // Uma parede enorme na frente da câmera...
        mundo.add(Quad::new(
            Color::new(-100.0, -100.0, -1.0),
            Color::new(200.0, 0.0, 0.0),
            Color::new(0.0, 200.0, 0.0),
            Material::difuso(cor_parede),
        ));
        // ...e uma luz enorme atrás da câmera, que a parede sempre "enxerga".
        mundo.add(Quad::new(
            Color::new(-100.0, -100.0, 1.0),
            Color::new(200.0, 0.0, 0.0),
            Color::new(0.0, 200.0, 0.0),
            Material::Luz {
                cor: Color::new(1.0, 1.0, 1.0),
            },
        ));
        let raio = Ray::new(Color::zero(), Color::new(0.0, 0.0, -1.0));
        let preto = Fundo::Cor(Color::zero());
        let mut rng = Rng::new(2);
        for _ in 0..100 {
            let cor = ray_color(&raio, &mundo, preto, &mut rng, 2);
            assert!((cor - cor_parede).length() < 1e-9, "{cor:?}");
        }
    }
}

//! O coração do ray tracer: calcula a cor de cada pixel.

use crate::camera::Camera;
use crate::hittable::Hittable;
use crate::random::Rng;
use crate::ray::Ray;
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

/// Calcula a cor que um raio "enxerga".
///
/// O raio quica de objeto em objeto. A cada quique, o material absorve parte
/// da luz (`atenuacao`). Quando o raio escapa para o céu, a cor final é a cor
/// do céu multiplicada por tudo o que foi absorvido no caminho.
pub fn ray_color<H: Hittable + ?Sized>(
    raio: &Ray,
    mundo: &H,
    rng: &mut Rng,
    profundidade: u32,
) -> Color {
    let mut raio = *raio;
    let mut atenuacao = Color::new(1.0, 1.0, 1.0);

    for _ in 0..profundidade {
        // 0.001 em vez de 0.0 evita que o raio bata na própria superfície de onde saiu.
        match mundo.hit(&raio, 0.001, f64::INFINITY) {
            Some(hit) => match hit.material.scatter(&raio, &hit, rng) {
                Some((cor, novo_raio)) => {
                    atenuacao = atenuacao * cor;
                    raio = novo_raio;
                }
                None => return Color::zero(), // luz absorvida
            },
            None => return atenuacao * ceu(&raio),
        }
    }

    // Quicou demais: consideramos que a luz se perdeu.
    Color::zero()
}

/// Degradê de branco (horizonte) para azul (topo).
fn ceu(raio: &Ray) -> Color {
    let direcao = raio.direction.unit();
    let t = 0.5 * (direcao.y + 1.0);
    (1.0 - t) * Color::new(1.0, 1.0, 1.0) + t * Color::new(0.5, 0.7, 1.0)
}

/// Converte a soma das amostras em 3 bytes (0–255), com correção gama.
pub fn cor_para_bytes(soma: Color, amostras: u32) -> [u8; 3] {
    let escala = 1.0 / amostras as f64;
    // A raiz quadrada é a "correção gama": sem ela a imagem fica escura demais.
    let canal = |c: f64| (256.0 * (c * escala).sqrt().clamp(0.0, 0.999)) as u8;
    [canal(soma.x), canal(soma.y), canal(soma.z)]
}

/// Renderiza uma linha da imagem (`j = 0` é a linha de cima).
///
/// `saida` recebe `largura * canais` bytes. Use `canais = 3` para RGB (PNG)
/// ou `canais = 4` para RGBA (canvas do navegador).
///
/// Cada linha tem a própria semente aleatória. Por isso o resultado é idêntico
/// não importa a ordem em que as linhas são calculadas, nem quantas threads
/// trabalham ao mesmo tempo.
pub fn render_linha<H: Hittable + ?Sized>(
    mundo: &H,
    camera: &Camera,
    cfg: &RenderConfig,
    j: u32,
    saida: &mut [u8],
    canais: usize,
) {
    let mut rng = Rng::new(j as u64);
    let linha_de_baixo = cfg.altura - 1 - j;
    let largura = cfg.largura as f64;
    let altura = cfg.altura as f64;

    for (i, pixel) in saida.chunks_exact_mut(canais).enumerate() {
        let mut soma = Color::zero();
        // Antialiasing: vários raios levemente deslocados dentro do pixel.
        // O pixel `i` cobre o trecho [i, i + 1) de um total de `largura` pixels,
        // então dividimos por `largura` para que `s` e `t` fiquem entre 0 e 1.
        for _ in 0..cfg.amostras {
            let s = (i as f64 + rng.next_f64()) / largura;
            let t = (linha_de_baixo as f64 + rng.next_f64()) / altura;
            let raio = camera.get_ray(s, t, &mut rng);
            soma += ray_color(&raio, mundo, &mut rng, cfg.profundidade);
        }
        pixel[..3].copy_from_slice(&cor_para_bytes(soma, cfg.amostras));
        if canais == 4 {
            pixel[3] = 255; // totalmente opaco
        }
    }
}

/// Renderiza a imagem inteira em RGB.
///
/// `ao_terminar_linha` é chamado a cada linha pronta (útil para barra de progresso).
/// No terminal as linhas são divididas entre todos os núcleos do processador.
pub fn render<H, F>(mundo: &H, camera: &Camera, cfg: &RenderConfig, ao_terminar_linha: F) -> Vec<u8>
where
    H: Hittable + Sync + ?Sized,
    F: Fn() + Sync,
{
    let largura_linha = cfg.largura as usize * 3;
    let mut pixels = vec![0u8; largura_linha * cfg.altura as usize];

    let renderizar = |(j, linha): (usize, &mut [u8])| {
        render_linha(mundo, camera, cfg, j as u32, linha, 3);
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
        use crate::camera::CameraConfig;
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
        let espiao = Espiao(RefCell::new(Vec::new()));
        let mut linha = vec![0u8; 4 * 3];
        for j in 0..cfg.altura {
            render_linha(&espiao, &camera, &cfg, j, &mut linha, 3);
        }

        for d in espiao.0.borrow().iter() {
            // Projeta no plano z = -1 para ler a posição na janela.
            let (x, y) = (d.x / -d.z, d.y / -d.z);
            assert!((-2.0..=2.0).contains(&x), "x = {x} saiu da janela");
            assert!((-1.0..=1.0).contains(&y), "y = {y} saiu da janela");
        }
    }

    #[test]
    fn mundo_vazio_mostra_o_ceu() {
        let mundo = World::new();
        let olhando_para_cima = Ray::new(Color::zero(), Color::new(0.0, 1.0, 0.0));
        let cor = ray_color(&olhando_para_cima, &mundo, &mut Rng::new(0), 10);
        assert_eq!(cor, Color::new(0.5, 0.7, 1.0));
    }
}

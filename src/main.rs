//! Programa de terminal: renderiza uma cena usando todos os núcleos e salva um PNG.
//!
//! Exemplos:
//!   cargo run --release
//!   cargo run --release -- --cena aleatoria --largura 1200 --amostras 200 --abertura 0.1

use std::error::Error;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::str::FromStr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use raytracer::render::{render, RenderConfig};
use raytracer::scene::{construir, CenaId, OpcoesCena, SEMENTE_PADRAO};

/// Maior largura ou altura aceita. Evita que um erro de digitação
/// (ex.: `--largura 800000`) tente reservar dezenas de GB de memória.
const LADO_MAXIMO: u32 = 16_384;

const AJUDA: &str = "\
raytracer — renderiza cenas 3D com ray tracing

USO:
    raytracer [OPÇÕES]

OPÇÕES:
    --cena <nome>          classica | aleatoria | cornell (padrão: classica)
    --largura <px>         largura da imagem             (padrão: 800)
    --altura <px>          altura da imagem              (padrão: 16:9; 1:1 na cornell)
    --amostras <n>         raios por pixel               (padrão: 100)
    --profundidade <n>     quiques máximos por raio      (padrão: 50)
    --angulo <graus>       gira a câmera ao redor da cena (padrão: 0)
    --abertura <valor>     desfoque da lente, ex.: 0.1   (padrão: depende da cena)
    --semente <n>          sorteia outra cena aleatória  (padrão: 2026)
    --saida <arquivo.png>  onde salvar                   (padrão: imagem.png)
    -h, --ajuda            mostra esta mensagem
";

struct Args {
    cena: CenaId,
    largura: u32,
    altura: Option<u32>,
    amostras: u32,
    profundidade: u32,
    angulo: f64,
    /// `None` = usa o desfoque sugerido pela cena.
    abertura: Option<f64>,
    semente: u64,
    saida: String,
}

impl Default for Args {
    fn default() -> Self {
        Args {
            cena: CenaId::Classica,
            largura: 800,
            altura: None,
            amostras: 100,
            profundidade: 50,
            angulo: 0.0,
            abertura: None,
            semente: SEMENTE_PADRAO,
            saida: "imagem.png".to_string(),
        }
    }
}

fn main() {
    if let Err(erro) = executar() {
        eprintln!("erro: {erro}");
        eprintln!("Use --ajuda para ver as opções.");
        std::process::exit(1);
    }
}

fn executar() -> Result<(), Box<dyn Error>> {
    let args = ler_args()?;

    let largura = args.largura;
    // Sem --altura, usa a proporção da cena (16:9, ou quadrada na Cornell box).
    // Em f64 a conta não estoura; o limite abaixo garante que o valor é razoável.
    let altura = args.altura.unwrap_or_else(|| {
        (largura as f64 / args.cena.proporcao_padrao())
            .round()
            .min(u32::MAX as f64) as u32
    });
    if largura == 0 || altura == 0 || args.amostras == 0 || args.profundidade == 0 {
        return Err(
            "largura, altura, amostras e profundidade precisam ser maiores que zero".into(),
        );
    }
    if largura > LADO_MAXIMO || altura > LADO_MAXIMO {
        return Err(format!(
            "imagem grande demais ({largura}×{altura}); o máximo é {LADO_MAXIMO} pixels por lado"
        )
        .into());
    }

    let opcoes = OpcoesCena {
        proporcao: largura as f64 / altura as f64,
        angulo: args.angulo,
        abertura: args
            .abertura
            .unwrap_or_else(|| args.cena.abertura_padrao())
            .max(0.0),
        semente: args.semente,
    };
    let cena = construir(args.cena, &opcoes);
    let cfg = RenderConfig {
        largura,
        altura,
        amostras: args.amostras,
        profundidade: args.profundidade,
    };

    eprintln!(
        "Cena '{}' ({} objetos) · {}×{} px · {} amostras/pixel · {} thread(s)",
        args.cena.nome(),
        cena.mundo.len(),
        largura,
        altura,
        args.amostras,
        rayon::current_num_threads()
    );

    // Contador compartilhado entre as threads para a barra de progresso.
    // `AtomicU32` pode ser alterado por várias threads ao mesmo tempo com segurança.
    let linhas_prontas = AtomicU32::new(0);
    // Maior porcentagem já mostrada. Duas threads podem terminar linhas quase
    // juntas: o `Mutex` faz a comparação e a impressão acontecerem juntas,
    // uma thread por vez, então a barra nunca "volta".
    let mostrada = Mutex::new(0u32);
    let inicio = Instant::now();

    let pixels = render(&cena, &cfg, || {
        let prontas = linhas_prontas.fetch_add(1, Ordering::Relaxed) + 1;
        let porcentagem = (prontas as u64 * 100 / altura as u64) as u32;
        // Só imprime quando a porcentagem aumenta, para não poluir o terminal.
        let mut mostrada = mostrada.lock().unwrap();
        if porcentagem > *mostrada {
            *mostrada = porcentagem;
            eprint!("\rRenderizando... {porcentagem:3}%");
            let _ = std::io::stderr().flush();
        }
    });

    let tempo = inicio.elapsed();
    salvar_png(&args.saida, largura, altura, &pixels)?;
    eprintln!("\rPronto em {tempo:.2?}! Imagem salva em {}", args.saida);
    Ok(())
}

fn ler_args() -> Result<Args, String> {
    let mut args = Args::default();
    let mut entrada = std::env::args().skip(1);

    while let Some(opcao) = entrada.next() {
        if opcao == "-h" || opcao == "--ajuda" {
            print!("{AJUDA}");
            std::process::exit(0);
        }
        let valor = entrada
            .next()
            .ok_or_else(|| format!("faltou o valor de {opcao}"))?;

        match opcao.as_str() {
            "--cena" => {
                args.cena = CenaId::from_nome(&valor).ok_or_else(|| {
                    let nomes: Vec<_> = CenaId::TODAS.iter().map(|c| c.nome()).collect();
                    format!("cena desconhecida '{valor}' (use {})", nomes.join(", "))
                })?
            }
            "--largura" => args.largura = numero(&opcao, &valor)?,
            "--altura" => args.altura = Some(numero(&opcao, &valor)?),
            "--amostras" => args.amostras = numero(&opcao, &valor)?,
            "--profundidade" => args.profundidade = numero(&opcao, &valor)?,
            "--angulo" => args.angulo = numero(&opcao, &valor)?,
            "--abertura" => args.abertura = Some(numero(&opcao, &valor)?),
            "--semente" => args.semente = numero(&opcao, &valor)?,
            "--saida" => args.saida = valor,
            _ => return Err(format!("opção desconhecida: {opcao}")),
        }
    }
    Ok(args)
}

/// Converte texto em número, com uma mensagem de erro amigável.
fn numero<T: FromStr>(opcao: &str, valor: &str) -> Result<T, String> {
    valor
        .parse()
        .map_err(|_| format!("valor inválido para {opcao}: '{valor}'"))
}

fn salvar_png(caminho: &str, largura: u32, altura: u32, rgb: &[u8]) -> Result<(), Box<dyn Error>> {
    let arquivo = BufWriter::new(File::create(caminho)?);
    let mut encoder = png::Encoder::new(arquivo, largura, altura);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgb)?;
    Ok(())
}

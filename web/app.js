// Interface da demo: lê os controles, distribui o trabalho entre Web Workers
// e desenha no <canvas> cada faixa de linhas assim que ela fica pronta.
//
// A renderização é progressiva: a imagem aparece granulada quase na hora e
// vai ficando nítida conforme os workers acumulam mais amostras por pixel.

const $ = (id) => document.getElementById(id);
const canvas = $("tela");
const ctx = canvas.getContext("2d");

const LINHAS_POR_FAIXA = 4;
const TOTAL_WORKERS = Math.min(navigator.hardwareConcurrency || 4, 16);

let modulo = null;        // WebAssembly.Module compilado uma vez e compartilhado
let rust = null;          // instância na página, para consultar valores da cena
let pool = [];            // workers criados uma vez e reaproveitados
let renderAtual = 0;      // identifica o pedido de renderização mais recente
let trabalho = null;      // andamento do pedido atual

// ---------- Controles ----------

const formatos = {
  amostras: (v) => v,
  profundidade: (v) => v,
  angulo: (v) => `${v}°`,
  abertura: (v) => Number(v).toFixed(2),
};

function atualizarRotulos() {
  for (const [id, formatar] of Object.entries(formatos)) {
    document.querySelector(`output[for="${id}"]`).textContent = formatar($(id).value);
  }
  // A semente só muda a cena aleatória.
  $("semente").disabled = $("cena").value !== "1";
}

function lerParametros() {
  const cena = Number($("cena").value);
  const largura = Number($("largura").value);
  // A altura vem da proporção da cena, definida no Rust (a Cornell box é quadrada).
  const altura = Math.round(largura / rust.proporcao_padrao(cena));
  return {
    cena,
    largura,
    altura,
    amostras: Number($("amostras").value),
    profundidade: Number($("profundidade").value),
    angulo: Number($("angulo").value),
    abertura: Number($("abertura").value),
    // `>>> 0` garante um inteiro sem sinal de 32 bits, como o Rust espera.
    semente: Number($("semente").value) >>> 0,
  };
}

// ---------- Pool de workers ----------

function criarPool() {
  for (let indice = 0; indice < TOTAL_WORKERS; indice++) {
    const worker = new Worker("worker.js");
    worker.onmessage = receber;
    // Erros fora do try/catch do worker: worker.js não encontrado, erro de sintaxe etc.
    worker.onerror = (evento) => {
      evento.preventDefault();
      falhar(`Erro no worker: ${evento.message || "não foi possível iniciar o worker.js"}`);
    };
    worker.postMessage({ tipo: "modulo", modulo });
    pool.push(worker);
  }
}

// ---------- Renderização ----------

function renderizar() {
  if (pool.length === 0) criarPool();

  const id = ++renderAtual;
  const p = lerParametros();

  if (canvas.width !== p.largura || canvas.height !== p.altura) {
    canvas.width = p.largura;
    canvas.height = p.altura;
  }

  trabalho = {
    id,
    p,
    inicio: performance.now(),
    feito: 0,                          // linhas × amostras já calculadas
    total: p.altura * p.amostras,
    workersProntos: 0,
  };

  $("baixar").disabled = true;
  $("status").textContent = "Renderizando…";
  $("progresso").style.width = "0%";
  $("workers").textContent = TOTAL_WORKERS;

  // Um pedido novo faz cada worker abandonar o anterior na próxima faixa.
  pool.forEach((worker, indice) =>
    worker.postMessage({
      tipo: "renderizar",
      id,
      ...p,
      indice,
      workers: TOTAL_WORKERS,
      lote: LINHAS_POR_FAIXA,
    }),
  );
}

// Enquanto o usuário arrasta um controle chegam dezenas de eventos por segundo.
// Pedimos no máximo uma renderização por quadro da tela.
let agendado = false;
function agendarRenderizacao() {
  if (agendado) return;
  agendado = true;
  requestAnimationFrame(() => {
    agendado = false;
    renderizar();
  });
}

function receber({ data }) {
  if (!trabalho || data.id !== trabalho.id) return; // mensagem de um pedido antigo

  if (data.tipo === "faixa") {
    const imagem = new ImageData(data.bytes, trabalho.p.largura, data.quantidade);
    ctx.putImageData(imagem, 0, data.inicio);
    trabalho.feito += data.quantidade * data.amostras;
    $("progresso").style.width = `${(100 * trabalho.feito) / trabalho.total}%`;
  } else if (data.tipo === "fim") {
    if (++trabalho.workersProntos === TOTAL_WORKERS) concluir();
  } else if (data.tipo === "erro") {
    falhar(`Erro no worker: ${data.mensagem}`);
  }
}

function concluir() {
  const { p, inicio } = trabalho;
  const segundos = (performance.now() - inicio) / 1000;
  const raios = p.largura * p.altura * p.amostras;
  trabalho = null;

  $("tempo").textContent = `${segundos.toFixed(2)} s`;
  $("velocidade").textContent = formatarNumero(raios / segundos);
  $("baixar").disabled = false;
  $("status").textContent = `Pronto: ${p.largura}×${p.altura}, ${p.amostras} amostras por pixel.`;
}

// Se um worker falhar, a imagem nunca ficaria completa: paramos todos e
// mostramos o erro, em vez de deixar a página esperando para sempre.
// O pool é recriado no próximo pedido.
function falhar(mensagem) {
  renderAtual++;
  trabalho = null;
  pool.forEach((w) => w.terminate());
  pool = [];
  $("status").textContent = mensagem;
  $("baixar").disabled = true;
}

function formatarNumero(n) {
  if (n >= 1e6) return `${(n / 1e6).toFixed(1)} M`;
  if (n >= 1e3) return `${(n / 1e3).toFixed(0)} mil`;
  return n.toFixed(0);
}

function baixarPng() {
  canvas.toBlob((blob) => {
    const link = document.createElement("a");
    link.href = URL.createObjectURL(blob);
    link.download = `raytracer-${$("cena").selectedOptions[0].text.split(":")[0].toLowerCase()}.png`;
    link.click();
    // Libera a URL só depois: revogar logo após o click pode cancelar o download.
    setTimeout(() => URL.revokeObjectURL(link.href), 1000);
  });
}

// ---------- Inicialização ----------

async function carregarModulo() {
  try {
    // Compila enquanto baixa (mais rápido), se o servidor mandar o tipo certo.
    return await WebAssembly.compileStreaming(fetch("raytracer.wasm"));
  } catch {
    const resposta = await fetch("raytracer.wasm");
    if (!resposta.ok) throw new Error(`não encontrei raytracer.wasm (HTTP ${resposta.status})`);
    return WebAssembly.compile(await resposta.arrayBuffer());
  }
}

async function iniciar() {
  atualizarRotulos();

  for (const id of ["amostras", "profundidade", "angulo", "abertura"]) {
    $(id).addEventListener("input", atualizarRotulos);
  }
  // Câmera e desfoque: renderiza enquanto arrasta. Como a renderização é
  // progressiva, a primeira passada (1 amostra) aparece quase na hora.
  for (const id of ["angulo", "abertura"]) {
    $(id).addEventListener("input", agendarRenderizacao);
  }
  for (const id of ["amostras", "profundidade", "largura", "semente"]) {
    $(id).addEventListener("change", () => renderizar());
  }
  $("cena").addEventListener("change", () => {
    // O desfoque sugerido vem do Rust, o mesmo que a linha de comando usa.
    $("abertura").value = rust.abertura_padrao(Number($("cena").value));
    atualizarRotulos();
    renderizar();
  });
  $("renderizar").addEventListener("click", () => renderizar());
  $("baixar").addEventListener("click", baixarPng);

  try {
    modulo = await carregarModulo();
    rust = (await WebAssembly.instantiate(modulo, {})).exports;
  } catch (erro) {
    $("status").textContent = `Não foi possível carregar o WebAssembly: ${erro.message}`;
    return;
  }
  $("renderizar").disabled = false;
  renderizar();
}

iniciar();

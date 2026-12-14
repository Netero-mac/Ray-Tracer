// Interface da demo: lê os controles, distribui o trabalho entre Web Workers
// e desenha no <canvas> cada faixa de linhas assim que ela fica pronta.

const $ = (id) => document.getElementById(id);
const canvas = $("tela");
const ctx = canvas.getContext("2d");

const RESOLUCOES = {
  320: [320, 180],
  640: [640, 360],
  960: [960, 540],
  1280: [1280, 720],
};
// Desfoque padrão de cada cena (a aleatória fica mais bonita com um pouco).
const ABERTURA_PADRAO = { 0: 0, 1: 0.1 };
const LINHAS_POR_FAIXA = 4;
const TOTAL_WORKERS = Math.min(navigator.hardwareConcurrency || 4, 16);

let modulo = null;        // WebAssembly.Module compilado uma vez e compartilhado
let workers = [];
let renderAtual = 0;      // identifica a renderização mais recente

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
}

function lerParametros() {
  const [largura, altura] = RESOLUCOES[$("resolucao").value];
  return {
    cena: Number($("cena").value),
    largura,
    altura,
    amostras: Number($("amostras").value),
    profundidade: Number($("profundidade").value),
    angulo: Number($("angulo").value),
    abertura: Number($("abertura").value),
  };
}

// ---------- Renderização ----------

function renderizar({ previa = false } = {}) {
  // Cancela qualquer renderização em andamento.
  workers.forEach((w) => w.terminate());
  workers = [];

  const id = ++renderAtual;
  const p = lerParametros();
  // Na prévia usamos só 2 amostras por pixel: fica granulado, mas é instantâneo.
  if (previa) p.amostras = Math.min(p.amostras, 2);

  if (canvas.width !== p.largura || canvas.height !== p.altura) {
    canvas.width = p.largura;
    canvas.height = p.altura;
  }

  const totalFaixas = Math.ceil(p.altura / LINHAS_POR_FAIXA);
  let faixasProntas = 0;
  let workersProntos = 0;
  const inicio = performance.now();

  $("baixar").disabled = true;
  $("status").textContent = previa ? "Prévia…" : "Renderizando…";
  $("progresso").style.width = "0%";
  $("workers").textContent = TOTAL_WORKERS;

  for (let indice = 0; indice < TOTAL_WORKERS; indice++) {
    const worker = new Worker("worker.js");
    workers.push(worker);

    worker.onmessage = ({ data }) => {
      if (id !== renderAtual) return; // mensagem de uma renderização antiga

      if (data.tipo === "linhas") {
        const imagem = new ImageData(data.bytes, p.largura, data.quantidade);
        ctx.putImageData(imagem, 0, data.inicio);
        faixasProntas++;
        $("progresso").style.width = `${(100 * faixasProntas) / totalFaixas}%`;
      } else if (data.tipo === "fim") {
        worker.terminate();
        if (++workersProntos === TOTAL_WORKERS) concluir(p, inicio, previa);
      } else if (data.tipo === "erro") {
        falhar(`Erro no worker: ${data.mensagem}`);
      }
    };

    // Erros que acontecem fora do try/catch do worker: worker.js não encontrado,
    // erro de sintaxe etc. Sem isto, a página ficaria em "Renderizando…" para sempre.
    worker.onerror = (evento) => {
      evento.preventDefault();
      if (id !== renderAtual) return;
      falhar(`Erro no worker: ${evento.message || "não foi possível iniciar o worker.js"}`);
    };

    worker.postMessage({
      modulo,
      ...p,
      indice,
      total: TOTAL_WORKERS,
      lote: LINHAS_POR_FAIXA,
    });
  }
}

function concluir(p, inicio, previa) {
  const segundos = (performance.now() - inicio) / 1000;
  const raios = p.largura * p.altura * p.amostras;
  workers = [];

  $("tempo").textContent = `${segundos.toFixed(2)} s`;
  $("velocidade").textContent = formatarNumero(raios / segundos);
  $("baixar").disabled = previa;
  $("status").textContent = previa
    ? "Prévia pronta. Solte o controle para renderizar com qualidade total."
    : `Pronto: ${p.largura}×${p.altura}, ${p.amostras} amostras por pixel.`;
}

// Se um worker falhar, a imagem nunca ficaria completa: paramos todos os outros
// e mostramos o erro, em vez de deixar a página esperando para sempre.
function falhar(mensagem) {
  renderAtual++; // faz as mensagens que ainda chegarem serem ignoradas
  workers.forEach((w) => w.terminate());
  workers = [];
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
  // Câmera e desfoque: prévia enquanto arrasta, render completo ao soltar.
  for (const id of ["angulo", "abertura"]) {
    $(id).addEventListener("input", () => renderizar({ previa: true }));
  }
  for (const id of ["angulo", "abertura", "amostras", "profundidade", "resolucao"]) {
    $(id).addEventListener("change", () => renderizar());
  }
  $("cena").addEventListener("change", () => {
    $("abertura").value = ABERTURA_PADRAO[$("cena").value] ?? 0;
    atualizarRotulos();
    renderizar();
  });
  $("renderizar").addEventListener("click", () => renderizar());
  $("baixar").addEventListener("click", baixarPng);

  try {
    modulo = await carregarModulo();
  } catch (erro) {
    $("status").textContent = `Não foi possível carregar o WebAssembly: ${erro.message}`;
    return;
  }
  $("renderizar").disabled = false;
  renderizar();
}

iniciar();
